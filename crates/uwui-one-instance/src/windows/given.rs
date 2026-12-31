//! What a start gives another on Windows, as bytes: numbers of the machine's order, and UTF-16 units, which need not be text.
//! It comes from any program of the session.

use crate::start::MOST;

/// What a start gives, and by what it is answered.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Given {
    /// The moment from which the start no longer waits, on the clock of the machine: taken later, it would be opened twice.
    pub(super) until: u64,
    /// The start's process, and which of its questions this one is: the events that answer it are named by both.
    pub(super) process: u32,
    pub(super) question: u32,
    /// Empty for none.
    pub(super) folder: Vec<u16>,
    pub(super) arguments: Vec<Vec<u16>>,
}

impl Given {
    pub(super) fn write(&self) -> Vec<u8> {
        let mut bytes = self.until.to_ne_bytes().to_vec();
        bytes.extend(self.process.to_ne_bytes());
        bytes.extend(self.question.to_ne_bytes());
        for text in std::iter::once(&self.folder).chain(&self.arguments) {
            // Bounded far below by what a start may give.
            let length = u32::try_from(text.len()).unwrap_or(u32::MAX);
            bytes.extend(length.to_ne_bytes());
            bytes.extend(text.iter().flat_map(|unit| unit.to_ne_bytes()));
        }
        bytes
    }

    /// None where `bytes` do not read, hold more arguments than a start gives, or a zero, which no program is started with.
    pub(super) fn read(mut bytes: &[u8]) -> Option<Self> {
        let until = u64::from_ne_bytes(*take(&mut bytes)?);
        let process = number(&mut bytes)?;
        let question = number(&mut bytes)?;
        let folder = text(&mut bytes)?;
        let mut arguments = Vec::new();
        while !bytes.is_empty() {
            if arguments.len() == MOST {
                return None;
            }
            arguments.push(text(&mut bytes)?);
        }
        Some(Self {
            until,
            process,
            question,
            folder,
            arguments,
        })
    }
}

fn take<'a, const N: usize>(bytes: &mut &'a [u8]) -> Option<&'a [u8; N]> {
    let (first, rest) = bytes.split_first_chunk()?;
    *bytes = rest;
    Some(first)
}

fn number(bytes: &mut &[u8]) -> Option<u32> {
    take(bytes).copied().map(u32::from_ne_bytes)
}

fn text(bytes: &mut &[u8]) -> Option<Vec<u16>> {
    let length = usize::try_from(number(bytes)?).ok()?.checked_mul(2)?;
    let (text, rest) = bytes.split_at_checked(length)?;
    *bytes = rest;
    let (units, _) = text.as_chunks();
    let units: Vec<u16> = units.iter().copied().map(u16::from_ne_bytes).collect();
    (!units.contains(&0)).then_some(units)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn given(arguments: Vec<Vec<u16>>) -> Given {
        Given {
            until: u64::MAX - 1,
            process: 7,
            question: 8,
            folder: vec![0x43, 0x3a, 0x5c],
            arguments,
        }
    }

    #[test]
    fn what_a_start_gives_comes_back_whole() {
        // Empty, and half a pair, which is no text.
        let given = given(vec![vec![0x61], Vec::new(), vec![0xd800, 0x62]]);
        assert_eq!(Given::read(&given.write()), Some(given));
    }

    #[test]
    fn what_does_not_read_is_nothing() {
        let whole = given(vec![vec![0x61, 0x62], vec![0x63]]).write();
        // An argument less reads, as the bytes say no number of them.
        let fewer = [whole.len() - 6, whole.len() - 14];
        for end in 0..whole.len() {
            let read = Given::read(&whole[..end]);
            assert_eq!(read.is_some(), fewer.contains(&end), "{end}");
        }
        assert_eq!(Given::read(&given(vec![vec![0x61, 0]]).write()), None);
        assert!(Given::read(&given(vec![Vec::new(); MOST]).write()).is_some());
        assert_eq!(
            Given::read(&given(vec![Vec::new(); MOST + 1]).write()),
            None
        );
        // A length without its text, the longest there is.
        let mut long = given(Vec::new()).write();
        long.extend(u32::MAX.to_ne_bytes());
        assert_eq!(Given::read(&long), None);
    }
}
