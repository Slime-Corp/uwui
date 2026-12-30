use super::Malformed;

/// Reads a message from its first byte on.
///
/// Nothing is read past the message's end, and nothing is taken in memory for a length that the message says
/// before its bytes are there.
#[derive(Clone, Debug)]
pub struct Reader<'b> {
    bytes: &'b [u8],
    at: usize,
}

/// What a message holds, or a message: read from its bytes.
pub trait Read<'b>: Sized {
    /// Reads it, and leaves `reader` after it.
    ///
    /// # Errors
    ///
    /// Where the message ends before it, or says a length that cannot be.
    fn read(reader: &mut Reader<'b>) -> Result<Self, Malformed>;
}

impl<'b> Reader<'b> {
    /// Reads `bytes`, a whole message.
    #[must_use]
    pub fn new(bytes: &'b [u8]) -> Self {
        Self { bytes, at: 0 }
    }

    /// The next `count` bytes.
    ///
    /// # Errors
    ///
    /// Where fewer are left.
    pub fn take(&mut self, count: u64) -> Result<&'b [u8], Malformed> {
        let left = &self.bytes[self.at..];
        let count = usize::try_from(count).map_err(|_| Malformed)?;
        let taken = left.get(..count).ok_or(Malformed)?;
        self.at += count;
        Ok(taken)
    }

    /// Where it is, in bytes from the message's start.
    pub(crate) fn place(&self) -> usize {
        self.at
    }

    /// Passes over what brings it to a multiple of `to` bytes from `start`. The message may end before.
    ///
    /// The padding after the last list of a structure is left out by some servers.
    pub(crate) fn align(&mut self, start: usize, to: usize) {
        self.at = (start + (self.at - start).next_multiple_of(to)).min(self.bytes.len());
    }

    /// The next `count` values of one type, each of one byte or more.
    pub(crate) fn list<T: Read<'b>>(&mut self, count: u64) -> Result<Vec<T>, Malformed> {
        // As many as the bytes that are left, at the most: a false length is refused before the work.
        if count > (self.bytes.len() - self.at) as u64 {
            return Err(Malformed);
        }
        (0..count).map(|_| T::read(self)).collect()
    }
}

macro_rules! numbers {
    ($($number:ty),*) => {$(
        impl Read<'_> for $number {
            fn read(reader: &mut Reader<'_>) -> Result<Self, Malformed> {
                const SIZE: usize = size_of::<$number>();
                let bytes = reader.take(SIZE as u64)?;
                Ok(Self::from_ne_bytes(bytes.try_into().map_err(|_| Malformed)?))
            }
        }
    )*};
}

numbers!(u8, u16, u32, u64, i8, i16, i32, i64);

/// Any number but 0 is true, as X11's own library has it: what one client sends to another, the server does
/// not check.
impl Read<'_> for bool {
    fn read(reader: &mut Reader<'_>) -> Result<Self, Malformed> {
        Ok(u8::read(reader)? != 0)
    }
}

impl<'b, T: Read<'b> + Copy + Default, const COUNT: usize> Read<'b> for [T; COUNT] {
    fn read(reader: &mut Reader<'b>) -> Result<Self, Malformed> {
        let mut values = [T::default(); COUNT];
        for value in &mut values {
            *value = T::read(reader)?;
        }
        Ok(values)
    }
}
