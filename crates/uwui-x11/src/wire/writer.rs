use super::{Extension, Read, Server, USUAL, Unwritable};

/// What a message holds: written as its bytes.
pub trait Write {
    /// Writes it at the end of `to`.
    ///
    /// # Errors
    ///
    /// Where it has no bytes. What was written of it stays in `to`.
    fn write(&self, to: &mut Vec<u8>) -> Result<(), Unwritable>;
}

/// What a client asks of a server.
pub trait Request {
    /// The extension that it belongs to. None: the core protocol, which every server has.
    const EXTENSION: Option<&'static Extension>;

    /// Its number within its extension, or within the core protocol.
    const NUMBER: u8;

    /// Writes what follows its number: the byte beside it, room for its length, then the rest. The last bytes
    /// of padding are left out.
    ///
    /// [`write_request`] writes a request whole.
    ///
    /// # Errors
    ///
    /// Where it has no bytes. What was written of it stays in `to`.
    fn write_body(&self, to: &mut Vec<u8>) -> Result<(), Unwritable>;
}

/// A request that the server does not answer: it tells an error alone, if there is one.
pub trait Order: Request {}

/// A request that the server answers.
pub trait Question: Request {
    /// The same request whatever it borrows, by which its answer is known once the request is gone.
    type Lasting: Question + 'static;

    /// The answer, read from its whole packet.
    ///
    /// It does not look at the packet's first byte, which is 1 for an answer and 0 for an error: whoever cuts
    /// the packets does, or an error would be read as an answer.
    type Reply<'b>: Read<'b>;
}

/// Writes a request at the end of `to`, whole: its number, its length, what it says and its padding.
///
/// Past 65,535 units of 4 bytes, it takes the longer form of the extension BIG-REQUESTS, once
/// [`Server::take_longer_requests`] kept that the server does.
///
/// # Errors
///
/// Where the request has no bytes, where the server does not have its extension, or where it is longer than
/// the server takes. `to` is then as it was.
pub fn write_request<R: Request>(
    request: &R,
    server: &Server,
    to: &mut Vec<u8>,
) -> Result<(), Unwritable> {
    let start = to.len();
    let written = write_whole(request, server, start, to);
    if written.is_err() {
        to.truncate(start);
    }
    written
}

fn write_whole<R: Request>(
    request: &R,
    server: &Server,
    start: usize,
    to: &mut Vec<u8>,
) -> Result<(), Unwritable> {
    let major = match R::EXTENSION {
        None => R::NUMBER,
        Some(extension) => {
            let numbers = server.extension(extension);
            let numbers = numbers.ok_or(Unwritable::NoExtension(extension.name))?;
            numbers.major_opcode
        }
    };
    to.push(major);
    request.write_body(to)?;
    pad(to, start, 4);
    // The longer form counts the length that it adds.
    let is_longer = (to.len() - start) / 4 > USUAL as usize;
    let units = (to.len() - start) / 4 + usize::from(is_longer);
    let units = u32::try_from(units).map_err(|_| Unwritable::TooLong)?;
    if units > server.longest_request {
        return Err(Unwritable::TooLong);
    }
    if is_longer {
        // The usual length stays 0.
        to.splice(start + 4..start + 4, units.to_ne_bytes());
    } else {
        to[start + 2..start + 4].copy_from_slice(&fit::<_, u16>(units, "length")?.to_ne_bytes());
    }
    Ok(())
}

/// Writes what brings `to` to a multiple of `size` bytes from `start`.
pub(crate) fn pad(to: &mut Vec<u8>, start: usize, size: usize) {
    to.resize(start + (to.len() - start).next_multiple_of(size), 0);
}

/// `value` as the number that the message has room for, under this name.
pub(crate) fn fit<V, T: TryFrom<V>>(value: V, name: &'static str) -> Result<T, Unwritable> {
    T::try_from(value).map_err(|_| Unwritable::Unfit(name))
}

/// How many times `by` is in `count`, the length of the list of this name, which must hold nothing over.
pub(crate) fn whole(count: usize, by: usize, name: &'static str) -> Result<usize, Unwritable> {
    if count.is_multiple_of(by) {
        Ok(count / by)
    } else {
        Err(Unwritable::Unfit(name))
    }
}

macro_rules! numbers {
    ($($number:ty),*) => {$(
        impl Write for $number {
            fn write(&self, to: &mut Vec<u8>) -> Result<(), Unwritable> {
                to.extend_from_slice(&self.to_ne_bytes());
                Ok(())
            }
        }
    )*};
}

numbers!(u8, u16, u32, u64, i8, i16, i32, i64);

impl Write for bool {
    fn write(&self, to: &mut Vec<u8>) -> Result<(), Unwritable> {
        to.push(u8::from(*self));
        Ok(())
    }
}

impl<T: Write> Write for [T] {
    fn write(&self, to: &mut Vec<u8>) -> Result<(), Unwritable> {
        self.iter().try_for_each(|value| value.write(to))
    }
}
