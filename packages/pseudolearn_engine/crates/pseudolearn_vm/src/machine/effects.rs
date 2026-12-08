use crate::load::model::EffectSite;
use crate::machine::{Flow, Machine};
use crate::{Fault, PendingEffectRequest, evaluate::INVALID_BYTECODE};
use pseudolearn_runtime::{EffectOperation, HostCapability, HostValue};

impl Machine<'_> {
    pub(crate) fn effect_call(&mut self, site: u32) -> Result<Flow, Fault> {
        let function = std::sync::Arc::clone(&self.current);
        let site = function
            .effect_sites
            .get(usize::try_from(site).map_err(|_| INVALID_BYTECODE)?)
            .ok_or(INVALID_BYTECODE)?;
        let operation = site.operation;
        if let Some(reply) = self.effect_result.take() {
            let delivered = self.tasks.pending_effects.remove(&self.tasks.current);
            if delivered.is_some() {
                self.tasks.effect_set_generation = self.tasks.effect_set_generation.wrapping_add(1);
                self.boundary.hit = true;
            }
            self.event_effect_delivered(delivered.map_or(0, |request| request.effect_seq));
            self.complete_effect(site, operation, &reply)?;
            return Ok(Flow::Continue);
        }
        if self.try_local_effect_fast_path(site, operation)? {
            return Ok(Flow::Continue);
        }
        let arguments = self.effect_arguments(site, operation)?;
        if !operation.effect {
            return self.complete_local_effect(site, operation, &arguments);
        }
        self.request_effect(site, arguments)
    }

    fn try_local_effect_fast_path(
        &mut self,
        site: &EffectSite,
        operation: &'static EffectOperation,
    ) -> Result<bool, Fault> {
        if !operation.effect
            && let Some(value) = self.try_local_json_view(site, operation)?
        {
            self.complete_local_view(site, value)?;
            return Ok(true);
        }
        if !operation.effect
            && let Some(value) = self.try_local_json_build(site, operation)?
        {
            self.complete_local_view(site, value)?;
            return Ok(true);
        }
        if !operation.effect
            && let Some(value) = self.try_local_json_query(site, operation)?
        {
            let reply = pseudolearn_runtime::HostReply::Committed(value);
            self.complete_effect(site, operation, &reply)?;
            return Ok(true);
        }
        if let Some(value) = self.try_local_text_query(site, operation)? {
            let reply = pseudolearn_runtime::HostReply::Committed(value);
            self.complete_effect(site, operation, &reply)?;
            return Ok(true);
        }
        Ok(false)
    }

    fn effect_arguments(
        &self,
        site: &EffectSite,
        operation: &EffectOperation,
    ) -> Result<Vec<HostValue>, Fault> {
        site.arguments
            .iter()
            .zip(operation.parameters)
            .map(|(register, kind)| {
                let word = if EffectOperation::is_scalar(*kind) {
                    self.scalar(*register)?
                } else {
                    u64::from(self.reference(*register)?)
                };
                pseudolearn_runtime::decode_host_value(&self.heap, *kind, word)
                    .map_err(super::memory::memory_fault)
            })
            .collect()
    }

    fn effect_argument_words(
        &self,
        site: &EffectSite,
        operation: &EffectOperation,
    ) -> Result<Vec<u64>, Fault> {
        site.arguments
            .iter()
            .zip(operation.parameters)
            .map(|(register, kind)| {
                if EffectOperation::is_scalar(*kind) {
                    self.scalar(*register)
                } else {
                    self.reference(*register).map(u64::from)
                }
            })
            .collect()
    }

    fn try_local_json_view(
        &mut self,
        site: &EffectSite,
        operation: &EffectOperation,
    ) -> Result<Option<u64>, Fault> {
        if !pseudolearn_library::is_local_json_view(operation) {
            return Ok(None);
        }
        let receiver = pseudolearn_runtime::Handle(self.reference(site.capability)?);
        let words = self.effect_argument_words(site, operation)?;
        let collect = self.heap.may_collect_within(1) || self.options.inspect_memory;
        let mut roots = if collect {
            self.memory_roots()?
        } else {
            Vec::new()
        };
        if collect {
            roots
                .try_reserve(words.len().saturating_add(1))
                .map_err(|_| {
                    super::memory::memory_fault(pseudolearn_runtime::MemoryError::Resource)
                })?;
            roots.push(receiver);
            for (word, kind) in words.iter().zip(operation.parameters) {
                if !EffectOperation::is_scalar(*kind) {
                    roots.push(pseudolearn_runtime::Handle(
                        u32::try_from(*word).map_err(|_| INVALID_BYTECODE)?,
                    ));
                }
            }
        }
        let call = pseudolearn_library::LocalJsonViewCall::new(receiver, operation, &words, &roots);
        pseudolearn_library::local_json_view(&mut self.heap, call)
            .map_err(super::memory::memory_fault)
    }

    fn try_local_json_build(
        &mut self,
        site: &EffectSite,
        operation: &EffectOperation,
    ) -> Result<Option<u64>, Fault> {
        if !pseudolearn_library::is_local_json_build(operation) {
            return Ok(None);
        }
        let receiver = pseudolearn_runtime::Handle(self.reference(site.capability)?);
        let words = self.effect_argument_words(site, operation)?;
        let roots = match pseudolearn_library::local_json_build_cells(
            &self.heap, receiver, operation, &words,
        ) {
            Some(cells) => self.collection_roots(cells)?,
            None => self.memory_roots()?,
        };
        let call =
            pseudolearn_library::LocalJsonBuildCall::new(receiver, operation, &words, &roots);
        pseudolearn_library::local_json_build(&mut self.heap, call)
            .map_err(super::memory::memory_fault)
    }

    fn try_local_json_query(
        &self,
        site: &EffectSite,
        operation: &EffectOperation,
    ) -> Result<Option<HostValue>, Fault> {
        if operation.family != "json" {
            return Ok(None);
        }
        let receiver = pseudolearn_runtime::Handle(self.reference(site.capability)?);
        pseudolearn_library::local_json_query(&self.heap, receiver, operation)
            .map_err(super::memory::memory_fault)
    }

    fn try_local_text_query(
        &self,
        site: &EffectSite,
        operation: &EffectOperation,
    ) -> Result<Option<HostValue>, Fault> {
        let words = self.effect_argument_words(site, operation)?;
        pseudolearn_library::local_text_query(&self.heap, operation, &words)
            .map_err(super::memory::memory_fault)
    }

    fn complete_local_effect(
        &mut self,
        site: &EffectSite,
        operation: &EffectOperation,
        arguments: &[HostValue],
    ) -> Result<Flow, Fault> {
        let receiver = pseudolearn_runtime::Handle(self.reference(site.capability)?);
        let reply =
            match pseudolearn_library::local_operation(pseudolearn_library::LocalOperationRequest {
                heap: &self.heap,
                receiver,
                operation,
                arguments,
                maximum_json_depth: self.options.max_json_depth,
            })
            .map_err(super::memory::memory_fault)?
            {
                Some(value) => pseudolearn_runtime::HostReply::Committed(value),
                None => {
                    pseudolearn_runtime::local_effect(&self.heap, receiver, operation, arguments)
                        .map_err(super::memory::memory_fault)?
                }
            };
        self.complete_effect(site, operation, &reply)?;
        Ok(Flow::Continue)
    }

    fn request_effect(
        &mut self,
        site: &EffectSite,
        arguments: Vec<HostValue>,
    ) -> Result<Flow, Fault> {
        let operation = site.operation;
        let receiver = self.effect_receiver(site, operation)?;
        self.cursor.program_counter = self
            .cursor
            .program_counter
            .checked_sub(1)
            .ok_or(INVALID_BYTECODE)?;
        self.effect_seq = self.effect_seq.checked_add(1).ok_or(INVALID_BYTECODE)?;
        let request = PendingEffectRequest {
            effect_seq: self.effect_seq,
            capability_kind: operation.capability_family().to_owned(),
            operation: operation.identity.to_owned(),
            arguments_summary: format!("{{\"count\":{}}}", arguments.len()),
            source_node_id: Some(site.source_node_id),
            task_id: self.tasks.current.0,
            receiver,
            arguments,
        };
        if site.awaited {
            self.wait_task_effect(request)
        } else {
            Ok(Flow::AwaitingEffect(request))
        }
    }

    fn effect_receiver(
        &self,
        site: &EffectSite,
        operation: &EffectOperation,
    ) -> Result<Option<HostCapability>, Fault> {
        if operation.receiver.is_none() {
            return Ok(None);
        }
        let capability = pseudolearn_runtime::Handle(self.reference(site.capability)?);
        let receiver = pseudolearn_runtime::capability_token(&self.heap, capability)
            .map_err(super::memory::memory_fault)?;
        Ok(Some(receiver.into()))
    }
}
