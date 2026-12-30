use crate::protocol::xc_misc::GetXidRangeReply;
use crate::protocol::xproto::Setup;
use crate::wire::Malformed;

/// The ids that the server gave to this client for what it makes.
#[derive(Debug)]
pub(super) struct Ids {
    /// What they all have in common.
    base: u32,
    /// The bits by which they differ, which follow one another.
    mask: u32,
    /// The next one, if one is left, and the last of those that follow it.
    next: Option<u32>,
    last: u32,
    pub(super) more: More,
}

/// Where it stands with asking the server which ids are free again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum More {
    NotAsked,
    Asked,
    /// It has none, which was not told yet.
    None,
}

impl Ids {
    /// Those that a server gives as the connection opens.
    pub(super) fn new(setup: &Setup<'_>) -> Result<Self, Malformed> {
        let (base, mask) = (setup.resource_id_base, setup.resource_id_mask);
        // 0 is no id, and the server keeps for itself those that no client's base is in.
        let lowest = mask.isolate_lowest_one();
        let follow_one_another = mask & mask.wrapping_add(lowest) == 0;
        if base == 0 || mask == 0 || base & mask != 0 || !follow_one_another {
            return Err(Malformed);
        }
        Ok(Self {
            base,
            mask,
            next: Some(base),
            last: base | mask,
            more: More::NotAsked,
        })
    }

    /// What is between an id and the next.
    fn step(&self) -> u32 {
        self.mask.isolate_lowest_one()
    }

    pub(super) fn take(&mut self) -> Option<u32> {
        let id = self.next?;
        self.next = (id != self.last).then(|| id + self.step());
        Some(id)
    }

    /// Takes those that the server says are free, unless one of them is not this client's, by which it says
    /// that there is none.
    pub(super) fn fill(&mut self, free: &GetXidRangeReply) {
        let is_ours = |id: &u32| id & !self.mask == self.base;
        let first = Some(free.start_id).filter(is_ours);
        let last = free.count.checked_sub(1).and_then(|after| {
            let last = free.start_id.checked_add(after.checked_mul(self.step())?);
            last.filter(is_ours)
        });
        (self.next, self.more) = (None, More::None);
        if let (Some(_), Some(last)) = (first, last) {
            (self.next, self.last, self.more) = (first, last, More::NotAsked);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(base: u32, mask: u32) -> Result<Ids, Malformed> {
        Ids::new(&Setup {
            status: 1,
            protocol_major_version: 11,
            protocol_minor_version: 0,
            length: 0,
            release_number: 0,
            resource_id_base: base,
            resource_id_mask: mask,
            motion_buffer_size: 0,
            maximum_request_length: 0,
            image_byte_order: Default::default(),
            bitmap_format_bit_order: Default::default(),
            bitmap_format_scanline_unit: 0,
            bitmap_format_scanline_pad: 0,
            min_keycode: 0,
            max_keycode: 0,
            vendor: b"",
            pixmap_formats: Vec::new(),
            roots: Vec::new(),
        })
    }

    fn all(ids: &mut Ids) -> Vec<u32> {
        std::iter::from_fn(|| ids.take()).collect()
    }

    #[test]
    fn each_id_is_given_once() {
        assert_eq!(all(&mut ids(0x40, 0x3).unwrap()), [0x40, 0x41, 0x42, 0x43]);
        // The bits that differ need not be the lowest.
        assert_eq!(all(&mut ids(0x41, 0xc).unwrap()), [0x41, 0x45, 0x49, 0x4d]);
        // Up to the highest bit.
        let highest = &mut ids(1, 0xc000_0000).unwrap();
        assert_eq!(all(highest).len(), 4);
    }

    #[test]
    fn ids_that_cannot_be_are_refused() {
        for (base, mask) in [(0x40, 0), (0, 0x3), (0x41, 0x3), (0x40, 0x5)] {
            assert_eq!(ids(base, mask).err(), Some(Malformed), "{base:x} {mask:x}");
        }
    }

    #[test]
    fn only_ids_of_this_client_are_taken_again() {
        let mut ids = ids(0x40, 0xf).unwrap();
        let mut fill = |start_id, count| {
            ids.more = More::Asked;
            ids.fill(&GetXidRangeReply { start_id, count });
            (all(&mut ids), ids.more)
        };
        assert_eq!(fill(0x4e, 2), (vec![0x4e, 0x4f], More::NotAsked));
        // The first is how a server says that there is none.
        for (start, count) in [
            (0, 1),
            (0, 0),
            (0x40, 0),
            (0x4e, 3),
            (0x50, 1),
            (0x40, u32::MAX),
            (u32::MAX, u32::MAX),
        ] {
            assert_eq!(fill(start, count), (vec![], More::None), "{start:x}");
        }
    }
}
