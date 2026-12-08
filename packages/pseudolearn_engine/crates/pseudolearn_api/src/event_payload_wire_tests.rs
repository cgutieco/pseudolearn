use super::payload_value;
use pseudolearn_vm::{EventField, EventPayload};

#[test]
fn payload_value_matches_canonical_json_for_all_variants() -> Result<(), serde_json::Error> {
    let cases = vec![
        EventPayload::Decision {
            rama: "si".to_owned(),
            indice: None,
        },
        EventPayload::Decision {
            rama: "caso".to_owned(),
            indice: Some(2),
        },
        EventPayload::Call {
            nombre: "sumar".to_owned(),
        },
        EventPayload::Return {
            nombre: "sumar".to_owned(),
        },
        EventPayload::Output {
            texto: "hola\n\t\"mundo\"\x08".to_owned(),
        },
        EventPayload::InputReceived {
            texto: "entrada".to_owned(),
        },
        EventPayload::Failure {
            codigo: "divisionByZero".to_owned(),
        },
        EventPayload::Fields(vec![
            ("zeta", EventField::Flag(true)),
            ("alfa", EventField::Number(42)),
            ("medio", EventField::Text("texto\\slash".to_owned())),
        ]),
    ];
    for payload in cases {
        let direct = payload_value(&payload);
        let roundtrip: serde_json::Value = serde_json::from_str(&payload.to_canonical_json())?;
        assert_eq!(direct, roundtrip);
        assert_eq!(
            serde_json::to_string(&direct)?,
            serde_json::to_string(&roundtrip)?
        );
    }
    Ok(())
}
