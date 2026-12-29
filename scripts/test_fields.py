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
    long:
        HashMap<ElementId, HashMap<u32, String>>,
}

impl Ui {
    fn other(&self) {}
}

pub(crate) struct Node {
    pub(crate) key: Key,
}
"""
LISTED = "# why\nUi.slots\nUi.fonts\nUi.long\nNode.key\nUi.type: the tests alone read it\n"


class Fields(unittest.TestCase):
    def said(self, source=SOURCE, listed=LISTED, before=LISTED):
        return "\n".join(fields.problems(fields.fields(source), listed, before))

    def test_the_fields_of_both_are_read_and_nothing_else(self):
        self.assertEqual(fields.fields(SOURCE), ["Ui.slots", "Ui.fonts", "Ui.type", "Ui.long", "Node.key"])

    def test_a_list_that_says_each_field_passes(self):
        self.assertEqual(self.said(), "")

    def test_a_new_field_without_its_line_is_refused(self):
        source = SOURCE.replace("    slots", "    sudden: bool,\n    slots")
        self.assertRegex(self.said(source), "`Ui.sudden` is a new field")

    def test_a_new_field_whose_line_gives_no_reason_is_refused(self):
        source = SOURCE.replace("    slots", "    sudden: bool,\n    slots")
        for line in ["Ui.sudden\n", "Ui.sudden:\n", "Ui.sudden:  \n"]:
            self.assertRegex(self.said(source, LISTED + line), "`Ui.sudden` has no reason")
        self.assertEqual(self.said(source, LISTED + "Ui.sudden: every part asks it\n"), "")

    def test_a_new_field_without_a_reason_does_not_take_the_place_of_an_old_one(self):
        source, listed = SOURCE.replace(" slots:", " sudden:"), LISTED.replace("Ui.slots", "Ui.sudden")
        self.assertRegex(self.said(source, listed), "^`Ui.sudden` has no reason")
        self.assertEqual(self.said(source, listed, before=None), "", "the list has just come")

    def test_a_reason_is_not_taken_back(self):
        self.assertRegex(self.said(listed=LISTED.replace("Ui.type: the tests alone read it", "Ui.type")), "`Ui.type` has no reason")

    def test_a_field_gone_takes_its_line(self):
        source = SOURCE.replace("    slots: Vec<Slot>,\n", "")
        self.assertRegex(self.said(source), "`Ui.slots` is no field any more")
        self.assertEqual(self.said(source, LISTED.replace("Ui.slots\n", "")), "")

    def test_a_list_misread_is_refused(self):
        self.assertRegex(self.said(listed=LISTED + "Ui slots\n"), "a line that is not")
        self.assertRegex(self.said(listed=LISTED + "Ui.slots\n"), "twice")

    def test_a_structure_that_moved_is_told(self):
        with self.assertRaisesRegex(SystemExit, "`Node` and its fields are not found"):
            fields.fields(SOURCE.replace("struct Node", "struct Kept"))


if __name__ == "__main__":
    unittest.main()
