use super::blob::round_trip;
use super::*;
use crate::param::ParamId;

#[test]
fn blobs_encode_as_standard_base64() {
    for (bytes, text) in [
        (&b""[..], ""),
        (b"f", "Zg=="),
        (b"fo", "Zm8="),
        (b"foo", "Zm9v"),
        (b"foobar", "Zm9vYmFy"),
    ] {
        let (encoded, decoded) = round_trip(bytes);
        assert_eq!(encoded, text);
        assert_eq!(decoded.as_deref(), Some(bytes));
    }
    let all: Vec<u8> = (0..=255).collect();
    assert_eq!(round_trip(&all).1, Some(all));
}

#[test]
fn state_survives_json() {
    let mut state = ProcessorState {
        params: Vec::new(),
        blob: StateBlob(vec![0, 1, 2, 250]),
        chain: None,
    };
    state.set_param(ParamId(3), Some(0.5));
    state.set_param(ParamId(1), Some(2.0));
    let config = ProcessorConfig {
        processor: ProcessorId::new("clap:com.example.synth"),
        state,
        sandbox: None,
    };
    let text = serde_json::to_string(&config).unwrap();
    assert!(text.contains("\"AAEC+g==\""), "{text}");
    let back: ProcessorConfig = serde_json::from_str(&text).unwrap();
    assert_eq!(back, config);
    // Projects without a sandbox choice look as they did before it existed.
    assert!(!text.contains("sandbox"), "{text}");
    let sandboxed = ProcessorConfig {
        sandbox: Some(true),
        ..config
    };
    let text = serde_json::to_string(&sandboxed).unwrap();
    assert_eq!(
        serde_json::from_str::<ProcessorConfig>(&text).unwrap(),
        sandboxed
    );
    assert!(serde_json::from_str::<StateBlob>("\"abc\"").is_err());
}

#[test]
fn params_stay_sorted_and_unset_removes() {
    let mut state = ProcessorState::default();
    assert_eq!(state.set_param(ParamId(5), Some(1.0)), None);
    assert_eq!(state.set_param(ParamId(2), Some(3.0)), None);
    assert_eq!(state.set_param(ParamId(5), Some(4.0)), Some(1.0));
    assert_eq!(state.param(ParamId(5)), Some(4.0));
    assert_eq!(state.params[0].id, ParamId(2));
    assert_eq!(state.set_param(ParamId(2), None), Some(3.0));
    assert_eq!(state.param(ParamId(2)), None);
}
