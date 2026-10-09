# RFC: Bounding Graph Teardown Complexity to $O(N)$

## Problem Statement
The current implementation of `Ui::remove(widget_id)` in `crates/native-gui-core/src/ui.rs` performs a recursive topological teardown of the widget graph to prevent orphaned native handles. However, it discovers child nodes using a full scan of the widget dictionary:

```rust
let descendants: Vec<WidgetId> = self.widgets.iter()
    .filter(|(_, spec)| spec.parent == Some(widget_id))
    .map(|(&id, _)| id).collect();
```

Because this scan is performed recursively for every node in the tree being destroyed, tearing down a window of size $N$ requires $\sum_{i=1}^{N} |W|$ operations, where $|W|$ is the total number of widgets in the application. This yields a catastrophic $O(N^2)$ execution complexity. On a window with 10,000 nodes, a simple close operation requires 100,000,000 iterations inside the primary UI thread, triggering Application Not Responding (ANR) lockups.

## Academic Critique (Algorithmic Graph Theory)
A robust GUI abstraction must guarantee bounded execution time for structural mutations. Relying on a relational `parent` pointer without maintaining a localized adjacency list (children) trades topological efficiency for struct compactness, shifting the burden to the hottest path of window teardown. The system violates the strict topological teardown bounds expected of a production-grade layout engine.

## Proposed Solution: The Adjacency List Mapping
We must introduce a strict $O(1)$ child-lookup boundary.

### Option A: `WidgetSpec` Adjacency List
Extend `WidgetSpec` to maintain its own children:
```rust
pub struct WidgetSpec {
    // existing fields...
    pub children: Vec<WidgetId>,
}
```
*Maintenance*: `add_child` and `remove_child` must push/retain this list.

### Option B: `Ui` Adjacency Index
Maintain a parallel hash map in `Ui`:
```rust
pub struct Ui<B> {
    // existing fields...
    children_index: HashMap<WidgetId, Vec<WidgetId>>,
}
```

### Execution Semantics
By querying the adjacency list, `Ui::remove` becomes a strict Depth-First Search (DFS) that visits each edge exactly once. The complexity of removing a tree of size $N$ becomes bounded to $O(N)$, guaranteeing sub-millisecond teardown even for massive data grids.

## Plan
1. Adopt Option B (parallel index) to keep `WidgetSpec` serialization flat.
2. Update `add_child` and `remove_child` to mutate the index.
3. Update `Ui::remove` to query the index, replacing the $O(N^2)$ `.iter().filter()` scan.

