# The Native Contract

## Building cross-platform desktop applications in Rust with native-gui-rs

---

**First edition — living manuscript**

Tracks native-gui-rs `0.1.1` · Last synced 2026-09-14

---

*Companion volume to the native-gui-rs source repository:
`github.com/chrisliebert/native-gui-rs`*

---

### About the name

Every widget in this library is a contract.

Your application writes one body of code against one shared model. Each backend signs
the same contract: it takes that model and builds **real** controls — Win32 controls on
Windows, GTK4 controls on Linux, AppKit controls on macOS — and returns the platform's
events as one shared event type. The contract is not a slogan; it is the `Backend`
trait, a specific list of promises written in Rust and tested in the open.

This book is about how that contract is written, how each backend honors it, and how
you build applications on top of it.

---

*MIT License. The book is documentation for an MIT-licensed project and is distributed
under the same terms. The library's code is the source of truth for everything the book
describes; where the two disagree, the code wins and the book is corrected.*

**Next:** [Preface](01-preface.md) →
