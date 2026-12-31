use super::*;

const ORDER: &str = include_str!("../../../../docs/courses/README.md");

#[test]
fn every_lesson_file_holds_together() {
    assert!(lessons().len() > 60);
    for lesson in lessons() {
        let id = &lesson.id;
        assert!(!lesson.title.is_empty(), "{id}: no title");
        assert!(lesson.minutes > 0, "{id}: no reading time");
        assert!(!lesson.sections.is_empty(), "{id}: no parts");
        assert!(!lesson.sources.is_empty(), "{id}: no sources");
        for section in &lesson.sections {
            assert!(!section.blocks.is_empty(), "{id}: an empty part {}", section.heading);
            for block in &section.blocks {
                match block {
                    Block::Prose(text) => {
                        assert!(!text.contains("Your turn"), "{id}: a question left in the words");
                        assert!(!text.contains("> **Diagram"), "{id}: a note for the drawing is shown");
                    }
                    Block::Turn(turn) => {
                        let q = &turn.question;
                        assert!(turn.choices.len() >= 2, "{id}: {q} has nothing to pick");
                        assert_eq!(turn.choices.iter().filter(|c| c.right).count(), 1, "{id}: {q}");
                        assert!(turn.choices.iter().all(|c| !c.answer.is_empty()), "{id}: {q}");
                    }
                }
            }
        }
    }
}

#[test]
fn every_lesson_stands_once_in_the_list_of_its_course() {
    let listed: Vec<_> = courses().iter().flat_map(Course::lessons).map(|l| &l.id).collect();
    for lesson in lessons() {
        assert_eq!(
            listed.iter().filter(|id| ***id == lesson.id).count(),
            1,
            "{}",
            lesson.id
        );
    }
    assert_eq!(
        ORDER.matches(".md)").count(),
        listed.len(),
        "the list names a file that is not there"
    );
}

#[test]
fn a_lesson_reads_as_its_file_says() {
    let lesson = lessons()
        .iter()
        .find(|l| l.id == "iam/sam-cannot-open-a-file")
        .expect("the first lesson");
    assert_eq!(lesson.title, "Sam can’t open a file");
    assert_eq!(lesson.line, "IAM, level 1, lesson 3 · 3 minute read");
    assert_eq!(lesson.minutes, 3);
    assert_eq!(lesson.sections[0].heading, "Sam is told no");
    let Some(Block::Turn(turn)) = lesson.sections[0].blocks.last() else {
        panic!("a question ends the first part");
    };
    assert_eq!(turn.question, "Why did Google Cloud stop Sam?");
    assert_eq!(turn.choices[1].name, "Nobody has allowed Sam to open it.");
    assert!(turn.choices[1].right);
    assert_eq!(
        turn.choices[1].answer,
        "Yes. Google Cloud says no until something says yes."
    );
}

#[test]
fn the_course_list_says_how_far_somebody_is() {
    let lesson = &lessons()[0];
    let of = lesson.sections.len();
    assert_eq!(lesson.progress(0), "Not started");
    assert_eq!(lesson.progress(1), format!("On part 2 of {of}"));
    assert_eq!(lesson.progress(of), "Done");
}
