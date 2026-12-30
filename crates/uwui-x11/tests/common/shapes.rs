//! Bytes that are a message, laid out by hand from the protocol's specification rather than by either of the
//! two libraries that are judged.

use super::source::Source;

/// The bytes of the message of this name, the numbers in them random.
pub fn shape(name: &str, from: &mut Source<'_>) -> Vec<u8> {
    let mut bytes = Vec::new();
    match name {
        "GetAtomNameReply" => {
            let count = from.below(40);
            reply(&mut bytes, from);
            put(&mut bytes, 8, &(count as u16).to_ne_bytes());
            bytes.extend_from_slice(from.bytes(count));
        }
        "GetPropertyReply" => {
            let format = [0, 8, 16, 32][from.below(4)];
            let count = from.below(40);
            reply(&mut bytes, from);
            bytes[1] = format;
            put(&mut bytes, 16, &(count as u32).to_ne_bytes());
            bytes.extend_from_slice(from.bytes(count * usize::from(format / 8)));
        }
        "QueryClientIdsReply" => {
            let count = from.below(5);
            reply(&mut bytes, from);
            put(&mut bytes, 8, &(count as u32).to_ne_bytes());
            (0..count).for_each(|_| client_id(&mut bytes, from));
        }
        "ClientIdValue" => client_id(&mut bytes, from),
        "Setup" => setup(&mut bytes, from),
        "SetupFailed" => {
            let count = from.below(40);
            bytes.extend_from_slice(from.bytes(8));
            bytes[1] = count as u8;
            bytes.extend_from_slice(from.bytes(count));
        }
        "SetupAuthenticate" => {
            let units = from.below(10);
            bytes.extend_from_slice(from.bytes(8));
            put(&mut bytes, 6, &(units as u16).to_ne_bytes());
            bytes.extend_from_slice(from.bytes(units * 4));
        }
        "SetupRequest" => {
            let (name, data) = (from.below(40), from.below(40));
            bytes.extend_from_slice(from.bytes(12));
            put(&mut bytes, 6, &(name as u16).to_ne_bytes());
            put(&mut bytes, 8, &(data as u16).to_ne_bytes());
            bytes.extend_from_slice(from.bytes(name));
            pad(&mut bytes);
            bytes.extend_from_slice(from.bytes(data));
        }
        "Screen" => screen(&mut bytes, from),
        "Depth" => depth(&mut bytes, from),
        // Of one length: 32 bytes at the most, but for what follows them.
        _ if name.ends_with("Reply") => reply(&mut bytes, from),
        _ => bytes.extend_from_slice(from.bytes(32)),
    }
    pad(&mut bytes);
    if name.ends_with("Reply") {
        let units = (bytes.len() - 32) / 4;
        put(&mut bytes, 4, &(units as u32).to_ne_bytes());
    }
    bytes
}

fn put(bytes: &mut [u8], at: usize, value: &[u8]) {
    bytes[at..at + value.len()].copy_from_slice(value);
}

fn pad(bytes: &mut Vec<u8>) {
    bytes.resize(bytes.len().next_multiple_of(4), 0);
}

fn reply(bytes: &mut Vec<u8>, from: &mut Source<'_>) {
    bytes.extend_from_slice(from.bytes(32));
    bytes[0] = 1;
}

/// Who a client is: its number, the kinds asked, then a length in bytes of numbers of 4 bytes.
fn client_id(bytes: &mut Vec<u8>, from: &mut Source<'_>) {
    let count = from.below(4);
    bytes.extend_from_slice(from.bytes(8));
    // A length that is no multiple of 4 leaves the rest out.
    bytes.extend_from_slice(&((count * 4) as u32).to_ne_bytes());
    bytes.extend_from_slice(from.bytes(count * 4));
}

fn setup(bytes: &mut Vec<u8>, from: &mut Source<'_>) {
    let (vendor, formats, screens) = (from.below(30), from.below(8), from.below(3));
    bytes.extend_from_slice(from.bytes(40));
    put(bytes, 24, &(vendor as u16).to_ne_bytes());
    bytes[28] = screens as u8;
    bytes[29] = formats as u8;
    bytes.extend_from_slice(from.bytes(vendor));
    pad(bytes);
    bytes.extend_from_slice(from.bytes(formats * 8));
    (0..screens).for_each(|_| screen(bytes, from));
}

fn screen(bytes: &mut Vec<u8>, from: &mut Source<'_>) {
    let depths = from.below(4);
    bytes.extend_from_slice(from.bytes(39));
    bytes.push(depths as u8);
    (0..depths).for_each(|_| depth(bytes, from));
}

fn depth(bytes: &mut Vec<u8>, from: &mut Source<'_>) {
    let (visuals, start) = (from.below(4), bytes.len());
    bytes.extend_from_slice(from.bytes(8));
    put(bytes, start + 2, &(visuals as u16).to_ne_bytes());
    bytes.extend_from_slice(from.bytes(visuals * 24));
}
