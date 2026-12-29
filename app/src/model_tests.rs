use super::*;

fn mark_at(id: u64, x: f32) -> Mark {
    Mark::make(
        id,
        MarkKind::Arrow {
            a: [x, 0.0],
            b: [x + 10.0, 10.0],
            bend: None,
        },
        Style::default(),
    )
}

#[test]
fn undo_restores_the_previous_marks() {
    let mut history = History::new();
    let image = Arc::new(RgbaImage::new(2, 2));
    let first = Snap {
        image: Arc::clone(&image),
        marks: vec![mark_at(1, 0.0)],
        selected: vec![],
        region_sel: None,
        step_n: 1,
    };
    history.push(first.clone());
    let current = Snap {
        image,
        marks: vec![mark_at(1, 0.0), mark_at(2, 30.0)],
        selected: vec![2],
        region_sel: None,
        step_n: 1,
    };
    let restored = history.undo(current).expect("undo");
    assert_eq!(restored.marks.len(), 1);
    assert!(history.can_redo());
    assert!(!history.can_undo());
}

#[test]
fn translate_moves_every_corner() {
    let mut mark = mark_at(1, 4.0);
    mark.translate(5.0, -2.0);
    let MarkKind::Arrow { a, b, .. } = mark.kind else {
        panic!("arrow");
    };
    assert_eq!(a, [9.0, -2.0]);
    assert_eq!(b, [19.0, 8.0]);
}
