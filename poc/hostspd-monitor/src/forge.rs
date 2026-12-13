//! EXPERIMENTAL (FX-15): attacker model. Registers the Microsoft-Windows-DNS-Client provider GUID
//! from an ordinary process and writes forged 3018 v2 events ("cache lookup") that name another
//! process as the requester. Used only to test whether a consumer receives them and whether the
//! ADR-0016 provenance rule rejects them. Writes nothing but ETW events.
use windows_sys::Win32::System::Diagnostics::Etw::{
    EVENT_DATA_DESCRIPTOR, EVENT_DATA_DESCRIPTOR_0, EVENT_DESCRIPTOR, EventRegister,
    EventUnregister, EventWrite,
};
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::core::GUID;

const DNS_CLIENT: GUID = GUID::from_u128(0x1c95126e_7eea_49a9_a3fe_a378b03ddb4d);

fn data(bytes: &[u8]) -> EVENT_DATA_DESCRIPTOR {
    EVENT_DATA_DESCRIPTOR {
        Ptr: bytes.as_ptr() as u64,
        Size: bytes.len() as u32,
        Anonymous: EVENT_DATA_DESCRIPTOR_0 { Reserved: 0 },
    }
}

fn utf16z(s: &str) -> Vec<u8> {
    s.encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect()
}

/// Writes `count` forged events for `name` claiming `victim_pid` as the requester.
pub fn run(victim_pid: u32, count: u32, name: &str) -> Result<(), String> {
    // windows-sys 0.59 types the out handle as u64 but REGHANDLE (for EventWrite) as i64.
    let mut handle: u64 = 0;
    // SAFETY: valid GUID pointer, no callback, out pointer to a live u64.
    let rc = unsafe { EventRegister(&DNS_CLIENT, None, std::ptr::null(), &mut handle) };
    if rc != 0 {
        return Err(format!("EventRegister failed: {rc}"));
    }
    // Manifest values of 3018 v2 (FX-01): channel 16, level 4, opcode 0, task 0.
    let desc = EVENT_DESCRIPTOR {
        Id: 3018,
        Version: 2,
        Channel: 16,
        Level: 4,
        Opcode: 0,
        Task: 0,
        Keyword: 0x8000_0000_0000_0000,
    };
    let name = utf16z(name);
    let results = utf16z("192.0.2.150;");
    let qtype = 1u32.to_le_bytes();
    let options = 0x38u64.to_le_bytes(); // the S1 companion flags
    let status = 0u32.to_le_bytes();
    let pid = victim_pid.to_le_bytes();
    let mut failures = 0u32;
    for i in 0..count {
        let blob = (0x0F15_0000_0000u64 + u64::from(i)).to_le_bytes();
        let fields = [
            data(&name),
            data(&qtype),
            data(&options),
            data(&status),
            data(&results),
            data(&pid),
            data(&blob),
        ];
        // SAFETY: `handle` is registered; `fields` and the buffers they point to outlive the call.
        let rc = unsafe { EventWrite(handle as i64, &desc, fields.len() as u32, fields.as_ptr()) };
        if rc != 0 {
            failures += 1;
        }
    }
    // SAFETY: `handle` came from EventRegister and is unregistered once.
    unsafe { EventUnregister(handle as i64) };
    // SAFETY: no preconditions.
    let me = unsafe { GetCurrentProcessId() };
    println!("forger_pid={me} victim_pid={victim_pid} written={count} failures={failures}");
    Ok(())
}
