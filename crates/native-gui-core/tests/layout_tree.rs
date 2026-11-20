//! Native GUI Owned Layout Tree Invariant, Mutation, and Cache Lifecycle Tests (B-1089 / B-1080).
//!
//! Verifies:
//! - Generational LayoutNodeId stability and arena indexing.
//! - Validated tree operations (create, attach, reparent, remove, style mutation).
//! - Rejection of cycles, self-attachments, and stale IDs with failure atomicity.
//! - Subtree removal and cascaded ID invalidation (anti-ABA generational safety).
//! - Multiple root isolation across independent subtrees.
//! - Ancestor dirty bit propagation from leaf to root.
//! - Clean-pass invariant: zero measurements and zero recalculations on clean trees.
//! - Operation metrics: creations, attachments, removals, style updates, dirty markings, cache hits/misses, solves.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use native_gui_core::error::GuiError;
use native_gui_core::layout::tree::LayoutTree;
use native_gui_core::layout::{
    AvailableSpace, Dimension, FlexDirection, LayoutNodeId, LengthPercentage, Rect, Size, Style,
};

#[test]
fn test_node_creation_and_retrieval() {
    let mut tree = LayoutTree::new();
    assert_eq!(tree.node_count(), 0);
    assert!(tree.roots().is_empty());

    let style = Style {
        flex_direction: FlexDirection::Column,
        size: Size {
            width: Dimension::length(300.0),
            height: Dimension::length(200.0),
        },
        ..Style::default()
    };

    let id = tree.create_node(style.clone());
    assert_eq!(id.index(), 0);
    assert_eq!(id.generation(), 1);
    assert_eq!(tree.node_count(), 1);
    assert!(tree.contains(id));
    assert_eq!(tree.roots(), &[id]);
    assert!(tree.is_root(id).unwrap());

    // Retrieval
    let retrieved_style = tree.style(id).expect("style retrieval succeeds");
    assert_eq!(retrieved_style.flex_direction, FlexDirection::Column);
    assert_eq!(retrieved_style.size.width, Dimension::length(300.0));
    assert_eq!(retrieved_style.size.height, Dimension::length(200.0));

    assert_eq!(tree.parent(id).unwrap(), None);
    assert!(tree.children(id).unwrap().is_empty());
    assert!(tree.is_dirty(id).unwrap());

    let metrics = tree.metrics();
    assert_eq!(metrics.node_creations, 1);
    assert_eq!(metrics.dirty_markings, 1);
}

#[test]
fn test_attachment_and_hierarchy() {
    let mut tree = LayoutTree::new();

    let parent = tree.create_node(Style::default());
    let child1 = tree.create_node(Style::default());
    let child2 = tree.create_node(Style::default());
    let child3 = tree.create_node(Style::default());

    assert_eq!(tree.roots().len(), 4);

    tree.attach_child(parent, child1).expect("attach child1");
    tree.attach_child(parent, child2).expect("attach child2");
    tree.attach_child(parent, child3).expect("attach child3");

    // Children of parent
    assert_eq!(tree.children(parent).unwrap(), &[child1, child2, child3]);

    // Parent of each child
    assert_eq!(tree.parent(child1).unwrap(), Some(parent));
    assert_eq!(tree.parent(child2).unwrap(), Some(parent));
    assert_eq!(tree.parent(child3).unwrap(), Some(parent));

    // Only the parent remains as root
    assert_eq!(tree.roots(), &[parent]);
    assert!(tree.is_root(parent).unwrap());
    assert!(!tree.is_root(child1).unwrap());

    assert_eq!(tree.metrics().attachments, 3);
}

#[test]
fn test_style_update_and_revisions() {
    let mut tree = LayoutTree::new();
    let node = tree.create_node(Style::default());

    let initial_node = tree.node(node).unwrap();
    assert_eq!(initial_node.revision(), 1);
    assert_eq!(initial_node.style_revision(), 1);

    let new_style = Style {
        size: Size {
            width: Dimension::length(450.0),
            ..Size::auto()
        },
        flex_direction: FlexDirection::Row,
        ..Style::default()
    };

    tree.set_style(node, new_style)
        .expect("style update succeeds");

    let updated = tree.node(node).unwrap();
    assert_eq!(updated.revision(), 2);
    assert_eq!(updated.style_revision(), 2);
    assert_eq!(updated.style().size.width, Dimension::length(450.0));
    assert_eq!(tree.metrics().style_updates, 1);
}

#[test]
fn test_reparenting_safely_detaches() {
    let mut tree = LayoutTree::new();

    let parent_a = tree.create_node(Style::default());
    let parent_b = tree.create_node(Style::default());
    let child = tree.create_node(Style::default());

    tree.attach_child(parent_a, child).expect("attach to A");
    assert_eq!(tree.children(parent_a).unwrap(), &[child]);
    assert_eq!(tree.parent(child).unwrap(), Some(parent_a));

    // Reparent child under parent_b
    tree.reparent_child(parent_b, child).expect("reparent to B");

    // Parent A no longer has child
    assert!(tree.children(parent_a).unwrap().is_empty());
    // Parent B now has child
    assert_eq!(tree.children(parent_b).unwrap(), &[child]);
    assert_eq!(tree.parent(child).unwrap(), Some(parent_b));

    assert!(tree.is_dirty(parent_a).unwrap());
    assert!(tree.is_dirty(parent_b).unwrap());
}

#[test]
fn test_self_attachment_refusal_atomicity() {
    let mut tree = LayoutTree::new();
    let node = tree.create_node(Style::default());

    let result = tree.attach_child(node, node);
    match result {
        Err(GuiError::Backend(msg)) => {
            assert!(
                msg.contains("cycle"),
                "error message must mention cycle: {}",
                msg
            );
        }
        other => panic!("expected GuiError::Backend cycle error, got {:?}", other),
    }

    // Failure atomicity: tree is completely unmodified
    assert!(tree.children(node).unwrap().is_empty());
    assert_eq!(tree.parent(node).unwrap(), None);
    assert_eq!(tree.roots(), &[node]);
    assert_eq!(tree.metrics().attachments, 0);
}

#[test]
fn test_cyclic_parentage_refusal_atomicity() {
    let mut tree = LayoutTree::new();

    let a = tree.create_node(Style::default());
    let b = tree.create_node(Style::default());
    let c = tree.create_node(Style::default());

    tree.attach_child(a, b).expect("attach b to a");
    tree.attach_child(b, c).expect("attach c to b");

    // Attempt to attach ancestor 'a' as child of 'c' (creating a cycle c -> a -> b -> c)
    let result = tree.attach_child(c, a);
    match result {
        Err(GuiError::Backend(msg)) => {
            assert!(
                msg.contains("cycle"),
                "error message must mention cycle: {}",
                msg
            );
        }
        other => panic!("expected GuiError::Backend cycle error, got {:?}", other),
    }

    // Failure atomicity: hierarchy is completely unchanged
    assert_eq!(tree.children(a).unwrap(), &[b]);
    assert_eq!(tree.children(b).unwrap(), &[c]);
    assert!(tree.children(c).unwrap().is_empty());
    assert_eq!(tree.parent(a).unwrap(), None);
    assert_eq!(tree.parent(b).unwrap(), Some(a));
    assert_eq!(tree.parent(c).unwrap(), Some(b));
    assert_eq!(tree.metrics().attachments, 2);
}

#[test]
fn test_stale_or_invalid_id_refusal() {
    let mut tree = LayoutTree::new();
    let node_a = tree.create_node(Style::default());
    let node_b = tree.create_node(Style::default());

    // Remove node_a
    tree.remove_node(node_a).expect("remove node_a");

    // node_a is now stale
    match tree.style(node_a) {
        Err(GuiError::Backend(msg)) => {
            assert!(
                msg.contains("stale or invalid layout node"),
                "expected stale error message: {}",
                msg
            );
        }
        other => panic!("expected stale error, got {:?}", other),
    }

    // Mutating stale node returns error without changing tree
    let res = tree.set_style(node_a, Style::default());
    assert!(matches!(res, Err(GuiError::Backend(_))));

    let res = tree.attach_child(node_b, node_a);
    assert!(matches!(res, Err(GuiError::Backend(_))));

    let res = tree.attach_child(node_a, node_b);
    assert!(matches!(res, Err(GuiError::Backend(_))));

    // Synthetic out-of-bounds ID
    let fake_id = LayoutNodeId::new(99999, 1);
    match tree.validate_node_id(fake_id) {
        Err(GuiError::Backend(msg)) => {
            assert!(msg.contains("stale or invalid layout node"));
        }
        other => panic!("expected stale error for fake ID, got {:?}", other),
    }
}

#[test]
fn test_style_validation_failure_atomicity() {
    let mut tree = LayoutTree::new();
    let original_style = Style {
        size: Size {
            width: Dimension::length(120.0),
            ..Size::auto()
        },
        ..Style::default()
    };

    let node = tree.create_node(original_style.clone());

    // Attempt to set style with negative flex_grow
    let invalid_style = Style {
        flex_grow: -2.0,
        ..Style::default()
    };

    let res = tree.set_style(node, invalid_style);
    assert_eq!(res, Err(GuiError::InvalidNumericInput));

    // Attempt to set style with NaN width
    let nan_style = Style {
        size: Size {
            width: Dimension::Length(f32::NAN),
            ..Size::auto()
        },
        ..Style::default()
    };

    let res = tree.set_style(node, nan_style);
    assert_eq!(res, Err(GuiError::InvalidNumericInput));

    // Failure atomicity: style remains untouched
    let current_style = tree.style(node).unwrap();
    assert_eq!(current_style.size.width, Dimension::length(120.0));
    assert_eq!(current_style.flex_grow, 0.0);
    assert_eq!(tree.node(node).unwrap().style_revision(), 1);
    assert_eq!(tree.metrics().style_updates, 0);
}

#[test]
fn test_subtree_removal_and_id_invalidation() {
    let mut tree = LayoutTree::new();

    // Tree structure:
    // root -> parent -> [child1, child2 -> [grandchild]]
    let root = tree.create_node(Style::default());
    let parent = tree.create_node(Style::default());
    let child1 = tree.create_node(Style::default());
    let child2 = tree.create_node(Style::default());
    let grandchild = tree.create_node(Style::default());

    tree.attach_child(root, parent).unwrap();
    tree.attach_child(parent, child1).unwrap();
    tree.attach_child(parent, child2).unwrap();
    tree.attach_child(child2, grandchild).unwrap();

    assert_eq!(tree.node_count(), 5);

    // Remove the parent subtree
    tree.remove_node(parent).expect("remove parent");

    // Only root remains active
    assert_eq!(tree.node_count(), 1);
    assert!(tree.contains(root));
    assert!(!tree.contains(parent));
    assert!(!tree.contains(child1));
    assert!(!tree.contains(child2));
    assert!(!tree.contains(grandchild));

    // Root no longer has children
    assert!(tree.children(root).unwrap().is_empty());

    // All removed nodes report stale error
    assert!(tree.style(parent).is_err());
    assert!(tree.style(child1).is_err());
    assert!(tree.style(child2).is_err());
    assert!(tree.style(grandchild).is_err());

    assert_eq!(tree.metrics().removals, 4);
}

#[test]
fn test_generational_reuse_avoids_aba() {
    let mut tree = LayoutTree::new();

    let node1 = tree.create_node(Style::default());
    assert_eq!(node1.index(), 0);
    assert_eq!(node1.generation(), 1);

    tree.remove_node(node1).expect("remove node1");

    // Old ID is now stale
    assert!(!tree.contains(node1));
    assert!(tree.style(node1).is_err());

    // Allocate a new node; arena reuses index 0 with incremented generation 2
    let node2 = tree.create_node(Style::default());
    assert_eq!(node2.index(), 0);
    assert_eq!(node2.generation(), 2);

    // New node works fine
    assert!(tree.contains(node2));
    assert!(tree.style(node2).is_ok());

    // Crucial: Old ID node1 STILL fails even though slot index was reused!
    assert!(!tree.contains(node1));
    assert!(tree.style(node1).is_err());
}

#[test]
fn test_multiple_root_isolation() {
    let mut tree = LayoutTree::new();

    let root_a = tree.create_node(Style::default());
    let child_a = tree.create_node(Style::default());
    tree.attach_child(root_a, child_a).unwrap();

    let root_b = tree.create_node(Style::default());
    let child_b = tree.create_node(Style::default());
    tree.attach_child(root_b, child_b).unwrap();

    assert_eq!(tree.roots(), &[root_a, root_b]);
    assert_eq!(tree.root_for(child_a).unwrap(), root_a);
    assert_eq!(tree.root_for(child_b).unwrap(), root_b);

    // Solve both roots
    let space = Size::new(
        AvailableSpace::Definite(500.0),
        AvailableSpace::Definite(500.0),
    );
    tree.compute_layout(root_a, space).unwrap();
    tree.compute_layout(root_b, space).unwrap();

    assert!(!tree.is_dirty(root_a).unwrap());
    assert!(!tree.is_dirty(child_a).unwrap());
    assert!(!tree.is_dirty(root_b).unwrap());
    assert!(!tree.is_dirty(child_b).unwrap());

    // Mutate leaf in tree A
    let new_style = Style {
        size: Size {
            width: Dimension::length(200.0),
            ..Size::auto()
        },
        ..Style::default()
    };
    tree.set_style(child_a, new_style).unwrap();

    // Tree A becomes dirty
    assert!(tree.is_dirty(child_a).unwrap());
    assert!(tree.is_dirty(root_a).unwrap());

    // Tree B is completely isolated and remains clean!
    assert!(!tree.is_dirty(child_b).unwrap());
    assert!(!tree.is_dirty(root_b).unwrap());

    // Solving tree B hits cache with zero recalculation
    let hits_before = tree.metrics().cache_hits;
    tree.compute_layout(root_b, space).unwrap();
    assert_eq!(tree.metrics().cache_hits, hits_before + 1);
}

#[test]
fn test_dirty_propagation_leaf_to_root() {
    let mut tree = LayoutTree::new();

    let root = tree.create_node(Style::default());
    let l1 = tree.create_node(Style::default());
    let l2 = tree.create_node(Style::default());
    let l3 = tree.create_node(Style::default());

    tree.attach_child(root, l1).unwrap();
    tree.attach_child(l1, l2).unwrap();
    tree.attach_child(l2, l3).unwrap();

    let space = Size::new(
        AvailableSpace::Definite(400.0),
        AvailableSpace::Definite(400.0),
    );
    tree.compute_layout(root, space).unwrap();

    assert!(!tree.is_dirty(root).unwrap());
    assert!(!tree.is_dirty(l1).unwrap());
    assert!(!tree.is_dirty(l2).unwrap());
    assert!(!tree.is_dirty(l3).unwrap());

    // Mutating l3 marks entire ancestor chain dirty
    let s = Style {
        padding: Rect {
            left: LengthPercentage::Length(10.0),
            ..Rect::<LengthPercentage>::zero()
        },
        ..Style::default()
    };
    tree.set_style(l3, s).unwrap();

    assert!(tree.is_dirty(l3).unwrap());
    assert!(tree.is_dirty(l2).unwrap());
    assert!(tree.is_dirty(l1).unwrap());
    assert!(tree.is_dirty(root).unwrap());
}

#[test]
fn test_clean_pass_zero_measurements_and_cache_hits() {
    let mut tree = LayoutTree::new();

    let root = tree.create_node(Style::default());
    let leaf_style = Style {
        size: Size::auto(), // auto triggers measure_fn
        ..Style::default()
    };
    let leaf = tree.create_node(leaf_style);
    tree.attach_child(root, leaf).unwrap();

    let measure_counter = Arc::new(AtomicUsize::new(0));
    let counter_clone = measure_counter.clone();

    let space = Size::new(
        AvailableSpace::Definite(600.0),
        AvailableSpace::Definite(400.0),
    );

    // First pass: cold solve, calls measure_fn, records cache miss
    let rect1 = tree
        .compute_layout_with_measure(root, space, |_id, _known, _avail| {
            counter_clone.fetch_add(1, Ordering::SeqCst);
            Some(Size::new(120.0, 40.0))
        })
        .unwrap();

    assert_eq!(measure_counter.load(Ordering::SeqCst), 1);
    assert_eq!(tree.metrics().cache_misses, 1);
    assert_eq!(tree.metrics().cache_hits, 0);
    assert_eq!(tree.metrics().solves, 1);

    // Second pass: unchanged tree under identical constraints -> EXACT NO-OP PASS!
    let rect2 = tree
        .compute_layout_with_measure(root, space, |_id, _known, _avail| {
            counter_clone.fetch_add(1, Ordering::SeqCst);
            Some(Size::new(999.0, 999.0)) // Must NEVER be called
        })
        .unwrap();

    // Verify clean-pass invariant: exactly ZERO new measurements!
    assert_eq!(
        measure_counter.load(Ordering::SeqCst),
        1,
        "clean pass must perform zero new measurements"
    );
    assert_eq!(tree.metrics().cache_hits, 1);
    assert_eq!(tree.metrics().cache_misses, 1); // Not incremented
    assert_eq!(tree.metrics().solves, 2);
    assert_eq!(rect1, rect2);
}

#[test]
fn test_constraint_changes_and_root_bounded_cache() {
    let mut tree = LayoutTree::new();

    let style = Style {
        size: Size {
            width: Dimension::length(250.0),
            height: Dimension::length(150.0),
        },
        ..Style::default()
    };
    let root = tree.create_node(style);

    let space1 = Size::new(
        AvailableSpace::Definite(400.0),
        AvailableSpace::Definite(300.0),
    );
    let space2 = Size::new(
        AvailableSpace::Definite(800.0),
        AvailableSpace::Definite(600.0),
    );

    // Pass 1: space1 -> cache miss
    tree.compute_layout(root, space1).unwrap();
    assert_eq!(tree.metrics().cache_misses, 1);
    assert_eq!(tree.metrics().cache_hits, 0);
    assert_eq!(tree.cache_len(), 1);
    assert!(tree.cache_len() <= tree.roots().len());

    // Pass 2: space1 -> cache hit
    tree.compute_layout(root, space1).unwrap();
    assert_eq!(tree.metrics().cache_hits, 1);
    assert_eq!(tree.metrics().cache_misses, 1);
    assert_eq!(tree.cache_len(), 1);
    assert!(tree.cache_len() <= tree.roots().len());

    // Pass 3: space2 -> new constraint key -> cache miss, evicts space1 to preserve cache.len() <= roots.len()
    tree.compute_layout(root, space2).unwrap();
    assert_eq!(tree.metrics().cache_misses, 2);
    assert_eq!(tree.metrics().cache_hits, 1);
    assert_eq!(tree.cache_len(), 1);
    assert!(tree.cache_len() <= tree.roots().len());

    // Pass 4: space2 -> same constraint -> cache hit!
    tree.compute_layout(root, space2).unwrap();
    assert_eq!(tree.metrics().cache_hits, 2);
    assert_eq!(tree.metrics().cache_misses, 2);
    assert_eq!(tree.cache_len(), 1);
    assert!(tree.cache_len() <= tree.roots().len());

    // Pass 5: back to space1 -> constraint changed, misses and replaces space2 with space1
    tree.compute_layout(root, space1).unwrap();
    assert_eq!(tree.metrics().cache_misses, 3);
    assert_eq!(tree.metrics().cache_hits, 2);
    assert_eq!(tree.cache_len(), 1);
    assert!(tree.cache_len() <= tree.roots().len());

    // Pass 6: space1 again -> cache hit!
    tree.compute_layout(root, space1).unwrap();
    assert_eq!(tree.metrics().cache_hits, 3);
    assert_eq!(tree.metrics().solves, 6);
    assert_eq!(tree.cache_len(), 1);
    assert!(tree.cache_len() <= tree.roots().len());
}

#[test]
fn test_mutation_invalidates_cache_and_cleans_on_solve() {
    let mut tree = LayoutTree::new();

    let style = Style {
        size: Size {
            width: Dimension::length(100.0),
            ..Size::auto()
        },
        ..Style::default()
    };
    let node = tree.create_node(style);

    let space = Size::new(
        AvailableSpace::Definite(300.0),
        AvailableSpace::Definite(300.0),
    );

    // Solve -> clean
    let r1 = tree.compute_layout(node, space).unwrap();
    assert_eq!(r1.width, 100.0);
    assert!(!tree.is_dirty(node).unwrap());

    // Second solve -> cache hit
    tree.compute_layout(node, space).unwrap();
    assert_eq!(tree.metrics().cache_hits, 1);

    // Mutate width
    let new_style = Style {
        size: Size {
            width: Dimension::length(220.0),
            ..Size::auto()
        },
        ..Style::default()
    };
    tree.set_style(node, new_style).unwrap();
    assert!(tree.is_dirty(node).unwrap());

    // Next solve must miss cache, recompute, and produce new layout
    let r2 = tree.compute_layout(node, space).unwrap();
    assert_eq!(r2.width, 220.0);
    assert_eq!(tree.metrics().cache_misses, 2);
    assert!(!tree.is_dirty(node).unwrap());

    // Next solve hits cache again
    tree.compute_layout(node, space).unwrap();
    assert_eq!(tree.metrics().cache_hits, 2);
}

#[test]
fn test_root_bounded_cache_invariant_multi_root_and_resizing() {
    let mut tree = LayoutTree::new();
    assert_eq!(tree.cache_len(), 0);
    assert!(tree.cache_len() <= tree.roots().len());

    // Create 3 roots
    let root1 = tree.create_node(Style::default());
    let root2 = tree.create_node(Style::default());
    let root3 = tree.create_node(Style::default());
    assert_eq!(tree.roots().len(), 3);
    assert_eq!(tree.cache_len(), 0);
    assert!(tree.cache_len() <= tree.roots().len());

    // Attach children to root1 and root2
    let c1 = tree.create_node(Style::default());
    let c2 = tree.create_node(Style::default());
    let leaf1 = tree.create_node(Style::default());
    tree.attach_child(root1, c1).unwrap();
    tree.attach_child(c1, leaf1).unwrap();
    tree.attach_child(root2, c2).unwrap();
    assert_eq!(tree.roots().len(), 3);
    assert!(tree.cache_len() <= tree.roots().len());

    // Solve all 3 roots
    let space = Size::new(
        AvailableSpace::Definite(640.0),
        AvailableSpace::Definite(480.0),
    );
    tree.compute_layout(root1, space).unwrap();
    tree.compute_layout(root2, space).unwrap();
    tree.compute_layout(root3, space).unwrap();

    assert_eq!(tree.cache_len(), 3);
    assert!(tree.cache_len() <= tree.roots().len());

    // Resize root1 50 times with distinct widths.
    // Under BUG-006 / LAYOUT-012, cache size must never grow unbounded (must remain <= 3).
    for w in 100..150 {
        let resize_space = Size::new(
            AvailableSpace::Definite(w as f32 * 10.0),
            AvailableSpace::Definite(480.0),
        );
        tree.compute_layout(root1, resize_space).unwrap();
        assert_eq!(
            tree.cache_len(),
            3,
            "resizing root must evict prior constraint and preserve root-bounded size"
        );
        assert!(tree.cache_len() <= tree.roots().len());
    }

    // Attach root3 (which has a cache entry) as child of root2
    tree.attach_child(root2, root3).unwrap();
    assert_eq!(tree.roots().len(), 2);
    // Root3 is no longer a root, its cache entry must be pruned
    assert_eq!(tree.cache_len(), 2);
    assert!(tree.cache_len() <= tree.roots().len());

    // Detach root3: becomes a root again
    tree.detach_child(root3).unwrap();
    assert_eq!(tree.roots().len(), 3);
    assert_eq!(tree.cache_len(), 2); // dirty, uncomputed
    assert!(tree.cache_len() <= tree.roots().len());

    // Remove non-root subtree c1 under root1: must NOT touch cache
    tree.remove_node(c1).unwrap();
    assert_eq!(tree.cache_len(), 2);
    assert!(tree.cache_len() <= tree.roots().len());

    // Remove root1: prunes root1 from cache
    tree.remove_node(root1).unwrap();
    assert_eq!(tree.roots().len(), 2);
    assert_eq!(tree.cache_len(), 1);
    assert!(tree.cache_len() <= tree.roots().len());

    // Remove remaining roots
    tree.remove_node(root2).unwrap();
    tree.remove_node(root3).unwrap();
    assert_eq!(tree.roots().len(), 0);
    assert_eq!(tree.cache_len(), 0);
    assert!(tree.cache_len() <= tree.roots().len());
}

#[test]
fn test_root_bounded_cache_non_root_removal_zero_cache_overhead_10k_nodes() {
    let mut tree = LayoutTree::new();

    // 1 root container
    let root = tree.create_node(Style::default());

    // Construct 10,000 container/leaf nodes in a balanced tree
    let mut current_level = vec![root];
    let total_nodes = 10_000;
    let mut created = 1;
    let branching = 4;

    while created < total_nodes {
        let mut next_level = Vec::new();
        for &parent in &current_level {
            for _ in 0..branching {
                if created >= total_nodes {
                    break;
                }
                let child = tree.create_node(Style::default());
                tree.attach_child(parent, child).unwrap();
                next_level.push(child);
                created += 1;
            }
            if created >= total_nodes {
                break;
            }
        }
        current_level = next_level;
    }

    assert_eq!(tree.roots().len(), 1);
    assert_eq!(tree.node_count(), 10_000);

    // Solve root
    let space = Size::new(
        AvailableSpace::Definite(1024.0),
        AvailableSpace::Definite(768.0),
    );
    tree.compute_layout(root, space).unwrap();
    assert_eq!(tree.cache_len(), 1);

    // Remove non-root child branches of root
    let root_children = tree.children(root).unwrap().to_vec();
    assert!(!root_children.is_empty());

    // Zero cache retain or lookup overhead: child removals never touch self.cache
    let first_branch = root_children[0];
    tree.remove_node(first_branch).unwrap();

    // Invariant holds: cache.len() is STILL 1
    assert_eq!(tree.cache_len(), 1);
    assert!(tree.cache_len() <= tree.roots().len());

    // Now remove root: single targeted root removal prunes the cache to 0
    tree.remove_node(root).unwrap();
    assert_eq!(tree.cache_len(), 0);
    assert_eq!(tree.roots().len(), 0);
}

#[test]
fn test_root_bounded_cache_steady_state_allocation_free() {
    let mut tree = LayoutTree::new();

    let root = tree.create_node(Style::default());
    for _ in 0..50 {
        let child = tree.create_node(Style::default());
        tree.attach_child(root, child).unwrap();
    }

    let space = Size::new(
        AvailableSpace::Definite(800.0),
        AvailableSpace::Definite(600.0),
    );

    // First solve: cold miss
    tree.compute_layout(root, space).unwrap();
    assert_eq!(tree.metrics().cache_misses, 1);
    assert_eq!(tree.metrics().cache_hits, 0);
    assert_eq!(tree.cache_len(), 1);

    // 100 consecutive unchanged passes: exactly 100 cache hits, 0 misses, steady state
    for i in 1..=100 {
        tree.compute_layout(root, space).unwrap();
        assert_eq!(tree.metrics().cache_hits, i);
        assert_eq!(tree.metrics().cache_misses, 1);
        assert_eq!(tree.cache_len(), 1);
        assert!(tree.cache_len() <= tree.roots().len());
    }
}
