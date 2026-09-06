import os

with open("examples/gui_vulkan_paint.rs", "r", encoding="utf-8") as f:
    code = f.read()

bad_logic = """                        if !self.points.is_empty() && self.points.len() % 2 != 0 {
                            let last_pt = *self.points.last().unwrap();
                            self.points.push(last_pt);
                            self.points.push(new_pt);
                        } else {
                            self.points.push(new_pt);
                        }"""

good_logic = """                        if !self.points.is_empty() && self.points.len() % 2 == 0 {
                            // If even, we are continuing a stroke. 
                            // Take the last drawn point to start a new segment.
                            let last_pt = *self.points.last().unwrap();
                            self.points.push(last_pt);
                            self.points.push(new_pt);
                        } else {
                            // First point of a new stroke (len is 0)
                            // or we just popped the dangling point and now len is even?
                            // Actually, if we push one point, len is odd.
                            self.points.push(new_pt);
                        }"""

code = code.replace(bad_logic, good_logic)

with open("examples/gui_vulkan_paint.rs", "w", encoding="utf-8") as f:
    f.write(code)
