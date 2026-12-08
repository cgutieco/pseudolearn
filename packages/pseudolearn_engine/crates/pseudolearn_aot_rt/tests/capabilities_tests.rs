#![forbid(unsafe_code)]

use pseudolearn_aot_rt::{installed_transports, rt_aot_enable_local_zone, rt_aot_enable_network};

#[test]
fn capabilities_start_disabled_and_enable_idempotently() {
    let initial = installed_transports();
    assert!(initial.network.is_none());
    assert!(initial.local_zone.is_none());

    #[cfg(not(feature = "test-host"))]
    {
        use pseudolearn_aot_rt::AotHostProvider;
        use pseudolearn_runtime::{HostEffectProvider, HostEffectRequest, HostFailure, HostReply};
        let mut provider = AotHostProvider::with_arguments(Vec::new());
        let reply = provider.perform(&HostEffectRequest {
            effect_seq: 1,
            operation: "network_send".to_owned(),
            receiver: None,
            arguments: Vec::new(),
            result_capability: None,
            source_node_id: 0,
        });
        assert_eq!(
            reply,
            HostReply::Failed(HostFailure {
                code: "interrumpido".to_owned(),
                uncertain: false,
            })
        );
    }

    rt_aot_enable_network();
    rt_aot_enable_network();
    assert!(installed_transports().network.is_some());
    assert!(installed_transports().local_zone.is_none());

    rt_aot_enable_local_zone();
    rt_aot_enable_local_zone();
    assert!(installed_transports().network.is_some());
    assert!(installed_transports().local_zone.is_some());
}
