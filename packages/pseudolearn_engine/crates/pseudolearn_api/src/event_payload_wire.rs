use pseudolearn_vm::{EventField, EventPayload};
use serde_json::{Map, Value};

#[cfg(test)]
#[path = "event_payload_wire_tests.rs"]
mod event_payload_wire_tests;

pub(crate) fn payload_value(payload: &EventPayload) -> Value {
    match payload {
        EventPayload::Decision { rama, indice: None } => single_text("rama", rama),
        EventPayload::Decision {
            rama,
            indice: Some(index),
        } => {
            let mut fields = Map::with_capacity(2);
            fields.insert("indice".to_owned(), Value::from(*index));
            fields.insert("rama".to_owned(), Value::String(rama.clone()));
            Value::Object(fields)
        }
        EventPayload::Call { nombre } | EventPayload::Return { nombre } => {
            single_text("nombre", nombre)
        }
        EventPayload::Output { texto } | EventPayload::InputReceived { texto } => {
            single_text("texto", texto)
        }
        EventPayload::Failure { codigo } => single_text("codigo", codigo),
        EventPayload::Fields(fields) => map_fields(fields),
    }
}

fn single_text(key: &str, text: &str) -> Value {
    let mut fields = Map::with_capacity(1);
    fields.insert(key.to_owned(), Value::String(text.to_owned()));
    Value::Object(fields)
}

fn map_fields(fields: &[(&'static str, EventField)]) -> Value {
    let mut ordered: Vec<_> = fields.iter().collect();
    ordered.sort_by_key(|(name, _)| *name);
    let mut map = Map::with_capacity(ordered.len());
    for (name, field) in ordered {
        let converted = match field {
            EventField::Number(number) => Value::from(*number),
            EventField::Flag(flag) => Value::Bool(*flag),
            EventField::Text(text) => Value::String(text.clone()),
        };
        map.insert((*name).to_owned(), converted);
    }
    Value::Object(map)
}
