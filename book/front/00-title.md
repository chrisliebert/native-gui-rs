# The Native Contract

## Building cross-platform desktop applications in Rust with Native GUI

---

**First edition — living manuscript**

Tracks Native GUI `1.0.0` · Last synced 2026-10-15

---

*Companion volume to the Native GUI source repository:
`github.com/chrisliebert/native-gui-rs`*

---

### About the name

Every widget in this library is a contract.

You write one body of code against one shared model. Every backend signs the same
contract: it takes that model and builds **real** controls — Win32 on Windows, GTK4 on
Linux, AppKit on macOS — then returns the platform's events through one shared event
type. The contract is not a slogan; it is the `Backend`
trait, a specific list of promises written in Rust and tested in the open.

This book shows how that contract is written, how each backend honors it, and what
you build with it.

---

*Copyright © 2026 Chris Liebert. All rights reserved. Commercial publication.*

*This book is a proprietary commercial publication and is sold separately. It is not open source, public domain, or freely redistributable; no part of this publication may be reproduced, distributed, scanned, stored in a retrieval system, or transmitted in any form or by any means without prior written permission from the author. The accompanying Native GUI library code is open source under the MIT License and remains the source of truth for everything the book describes; where the two disagree, the code wins and the book is corrected.*

**Next:** [Preface](01-preface.md) →
