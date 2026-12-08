use super::{RequiredCapabilities, required_capabilities};
use pseudolearn_ir::parse_module;

#[test]
fn empty_module_requires_no_capabilities() -> Result<(), String> {
    let module = parse_module("module P es\nfunc @main() -> unit {\nb0() mass 0:\n  return\n}\n")?;
    assert_eq!(
        required_capabilities(&module),
        RequiredCapabilities {
            network: false,
            local_zone: false,
        }
    );
    Ok(())
}

#[test]
fn detects_network_and_local_zone_in_effect_call_and_await() -> Result<(), String> {
    let network_call = parse_module(
        "module P es\nfunc @main() -> unit {\nb0() mass 0:\n  %0 = const.i64 0\n  %1 = effect_call %0, network_send, i64, n1\n  return\n}\n",
    )?;
    assert_eq!(
        required_capabilities(&network_call),
        RequiredCapabilities {
            network: true,
            local_zone: false,
        }
    );
    let network_await = parse_module(
        "module P es\nfunc @main() -> unit {\nb0() mass 0:\n  %0 = const.i64 0\n  %1 = effect.await %0, network_send, i64, n1\n  return\n}\n",
    )?;
    assert_eq!(
        required_capabilities(&network_await),
        RequiredCapabilities {
            network: true,
            local_zone: false,
        }
    );
    let local_zone = parse_module(
        "module P es\nfunc @main() -> unit {\nb0() mass 0:\n  %0 = const.i64 0\n  %1 = effect_call %0, clock_local_now, i64, n1\n  return\n}\n",
    )?;
    assert_eq!(
        required_capabilities(&local_zone),
        RequiredCapabilities {
            network: false,
            local_zone: true,
        }
    );
    Ok(())
}
