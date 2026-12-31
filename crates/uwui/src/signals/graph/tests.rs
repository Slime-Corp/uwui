//! What a graph keeps as its nodes come and go.

use super::*;

fn value(held: i32) -> Value {
    Rc::new(RefCell::new(held))
}

fn places(graph: &Graph) -> (usize, usize) {
    let slots = graph.slots.borrow();
    let taken = slots.iter().filter(|slot| slot.node.is_some()).count();
    (taken, slots.len())
}

fn links(graph: &Graph, id: Id) -> usize {
    let slots = graph.slots.borrow();
    let node = node(&slots, id).expect("there");
    node.readers().or(node.sources()).expect("links").len()
}

/// Reads `source` as what runs now does.
fn read(graph: &Rc<Graph>, source: Handle) {
    let at = Location::caller();
    graph.refresh(source.id);
    graph.followed(source.id, at, at);
}

#[test]
fn what_runs_again_and_again_takes_no_more_room() {
    let at = Location::caller();
    let graph = Graph::new();
    let turn = graph.within_root(|| graph.signal(value(0), at));
    let builder = graph.observer(None, Rank::Value, at);
    let mut seen = Vec::new();
    for _ in 0..50 {
        graph.observe(builder, None, || {
            read(&graph, turn);
            for _ in 0..10 {
                let made = graph.signal(value(1), at);
                let source = made;
                let reads = Rc::clone(&graph);
                let work = Rc::new(move || {
                    read(&reads, source);
                    true
                });
                read(&graph, graph.memo(value(2), work, at));
            }
        });
        graph.clear_left();
        seen.push(places(&graph));
        assert_eq!((links(&graph, turn.id), links(&graph, builder)), (1, 11));
    }
    // The first run took what each takes; what goes makes room once the next is made.
    assert_eq!(seen[0].0, seen[49].0);
    assert_eq!(seen[1].1, seen[49].1);
    graph.leave(builder);
    graph.clear_left();
    assert_eq!(places(&graph).0, 2, "the interface's scope, and `turn`");
    assert_eq!(links(&graph, turn.id), 0);
    assert!(!graph.waits());
}

#[test]
fn a_link_taken_from_the_middle_leaves_the_others_right() {
    let at = Location::caller();
    let graph = Graph::new();
    let sources = [0; 3].map(|held| graph.within_root(|| graph.signal(value(held), at)));
    let readers = [(); 4].map(|()| graph.observer(None, Rank::Value, at));
    for reader in readers {
        graph.observe(reader, None, || sources.map(|source| read(&graph, source)));
        // Read twice in a row, a source is followed once.
        graph.observe(reader, None, || {
            for source in sources {
                read(&graph, source);
                read(&graph, source);
            }
        });
    }
    graph.observe(readers[1], None, || read(&graph, sources[2]));
    graph.observe(readers[0], None, || ());
    let slots = graph.slots.borrow();
    for source in sources {
        let held = node(&slots, source.id)
            .and_then(Node::readers)
            .expect("a source");
        for (at, link) in held.iter().enumerate() {
            let back = node(&slots, link.id)
                .and_then(Node::sources)
                .expect("a reader");
            let back = back[link.back as usize];
            assert_eq!((back.id, back.back as usize), (source.id, at));
        }
    }
    drop(slots);
    assert_eq!(sources.map(|source| links(&graph, source.id)), [2, 2, 3]);
}

#[test]
fn the_source_of_an_entry_goes_with_its_last_reader() {
    let at = Location::caller();
    let graph = Graph::new();
    let entry = Cell::new(None);
    graph.within_root(|| graph.followed_entry(&entry, at, at));
    assert_eq!(entry.get(), None, "nothing follows it");
    let reader = graph.observer(None, Rank::Value, at);
    graph.observe(reader, None, || graph.followed_entry(&entry, at, at));
    let made = entry.get().expect("made");
    assert!(graph.is_there(made));
    graph.observe(reader, None, || ());
    assert!(!graph.is_there(made));
    graph.observe(reader, None, || graph.followed_entry(&entry, at, at));
    assert!(graph.is_there(entry.get().expect("made again")));
}

#[test]
fn what_stays_and_read_what_went_runs_again() {
    let at = Location::caller();
    let graph = Graph::new();
    let mut scope = None;
    let gone = graph.within_scope(&mut scope, Reader::None, (Id::NONE, None), || {
        graph.signal(value(0), at)
    });
    let reader = graph.observer(None, Rank::Value, at);
    graph.observe(reader, None, || read(&graph, gone));
    graph.leave(scope.expect("made"));
    assert!(graph.is_there(gone.id), "until all is still");
    graph.clear_left();
    assert!(!graph.is_there(gone.id));
    assert!(graph.must_run(reader));
}

#[test]
fn an_entry_that_only_a_builder_that_runs_once_read_takes_no_room() {
    let at = Location::caller();
    let graph = Graph::new();
    let entry = Cell::new(None);
    graph.within_scope(&mut None, Reader::Once, (Id::NONE, None), || {
        graph.followed_entry(&entry, at, at);
    });
    assert_eq!((entry.get(), places(&graph).0), (None, 1));
    assert_eq!(graph.take_read_once().len(), 1, "it is told");
}

#[test]
fn observers_that_lie_within_each_other_s_views_still_run() {
    let graph = Graph::new();
    let at = Location::caller();
    let observers = [(); 2].map(|()| graph.observer(None, Rank::Effect, at));
    let [one, other] = observers;
    for (each, viewer) in [(one, other), (other, one)] {
        let view = graph.scope([Id::NONE, viewer], Vec::new());
        graph.within_scope(&mut Some(view), Reader::None, (Id::NONE, None), || {
            graph.given_again(each);
        });
        graph.set_work(each, Work::Effect(Rc::new(|_| {}), None));
        graph.mark(each);
    }
    let mut ran = Vec::new();
    while let Some((observer, _)) = graph.next() {
        graph.observe(observer, None, || ran.push(observer));
    }
    assert_eq!(ran, observers);
    assert!(!graph.waits());
}
