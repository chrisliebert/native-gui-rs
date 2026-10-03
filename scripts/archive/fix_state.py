import os

with open("examples/gui_vulkan_paint.rs", "r", encoding="utf-8") as f:
    code = f.read()

code = code.replace('pub points: Vec<Vertex>,', 'pub points: Vec<Vertex>,\n        pub was_mouse_down: bool,')
code = code.replace('points: Vec::new(),', 'points: Vec::new(),\n                was_mouse_down: false,')

logic_old = """                    if self.points.len() < 99990 {
                        let new_pt = Vertex { pos: [x_in, y_in, 0.0], color: [0.0, 1.0, 0.0] };
                        
                        if !self.points.is_empty() && self.points.len() % 2 == 0 {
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
                        }
                    }"""

logic_new = """                    if self.points.len() < 99990 {
                        let new_pt = Vertex { pos: [x_in, y_in, 0.0], color: [0.0, 1.0, 0.0] };
                        
                        if self.was_mouse_down {
                            if !self.points.is_empty() && self.points.len() % 2 == 0 {
                                let last_pt = *self.points.last().unwrap();
                                self.points.push(last_pt);
                                self.points.push(new_pt);
                            } else {
                                self.points.push(new_pt);
                            }
                        } else {
                            // First point of a new stroke
                            self.points.push(new_pt);
                        }
                    }"""
code = code.replace(logic_old, logic_new)

code = code.replace('if self.points.len() % 2 != 0 {\n                    self.points.pop();\n                }', 'if self.points.len() % 2 != 0 {\n                    self.points.pop();\n                }\n                self.was_mouse_down = false;')

code = code.replace('self.points.push(new_pt);\n                        }\n                    }', 'self.points.push(new_pt);\n                        }\n                    }\n                    self.was_mouse_down = True;')

with open("examples/gui_vulkan_paint.rs", "w", encoding="utf-8") as f:
    f.write(code.replace('True', 'true'))
