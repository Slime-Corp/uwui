"""Tests fields.py: python3 -I -B -m unittest discover --start-directory scripts --pattern "test_*.py"."""

import unittest

import fields

SOURCE = """\
pub struct Ui {
    slots: Vec<Slot>,
    /// Not a field: this.
    pub(crate) fonts: Fonts,
    #[cfg(test)]
    pub r#type: HashMap<
        u32,
        Vec<Made>,
    >,
}

impl Ui {
    fn other(&self) {}
}

pub(crate) struct Node {
    pub(crate) key: Key,
}
"""
LISTED = "# why\nwithout a reason: 3\nUi.slots\nUi.fonts\nNode.key\nUi.type: the tests alone read it\n"


class Fields(unittest.TestCase):
    def said(self, source=SOURCE, listed=LISTED):
        return "\n".join(fields.problems(fields.fields(source), listed))

    def test_the_fields_of_both_are_read_and_nothing_else(self):
        self.assertEqual(fields.fields(SOURCE), ["Ui.slots", "Ui.fonts", "Ui.type", "Node.key"])

    def test_a_list_that_says_each_field_passes(self):
        self.assertEqual(self.said(), "")

    def test_a_new_field_without_its_line_is_refused(self):
        source = SOURCE.replace("    slots", "    sudden: bool,\n    slots")
        self.assertRegex(self.said(source), "`Ui.sudden` is a new field")

    def test_a_new_field_whose_line_gives_no_reason_is_refused(self):
        source = SOURCE.replace("    slots", "    sudden: bool,\n    slots")
        for line in ["Ui.sudden\n", "Ui.sudden:\n", "Ui.sudden:  \n"]:
            self.assertRegex(self.said(source, LISTED + line), "4 fields .* have no reason, more than 3")
        self.assertEqual(self.said(source, LISTED + "Ui.sudden: every part asks it\n"), "")

    def test_a_field_gone_takes_its_line_and_the_count_falls(self):
        source = SOURCE.replace("    slots: Vec<Slot>,\n", "")
        self.assertRegex(self.said(source), "`Ui.slots` is no field any more")
        self.assertRegex(self.said(source, LISTED.replace("Ui.slots\n", "")), "2 fields .* fewer than 3: lower that number")

    def test_a_list_misread_is_refused(self):
        self.assertRegex(self.said(listed=LISTED + "Ui slots\n"), "a line that is not")
        self.assertRegex(self.said(listed=LISTED + "Ui.slots\n"), "twice")
        self.assertRegex(self.said(listed=LISTED.replace("without a reason: 3\n", "")), "does not say how many")

    def test_a_structure_that_moved_is_told(self):
        with self.assertRaisesRegex(SystemExit, "`Node` and its fields are not found"):
            fields.fields(SOURCE.replace("struct Node", "struct Kept"))


if __name__ == "__main__":
    unittest.main()
