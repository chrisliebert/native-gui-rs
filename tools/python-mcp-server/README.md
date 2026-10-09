# python-mcp-server

A production-ready [Model Context Protocol](https://modelcontextprotocol.io) server
written in Python and built on **FastMCP** (`mcp.server.fastmcp`). It exposes a
small, **sandboxed** toolkit for local code and text work and returns
**structured (Pydantic) output** for every tool.

## Features

- **Filesystem tools** — read, list, and search files, confined to configurable
  sandbox roots (`..` traversal, absolute escapes, and symlink escapes are rejected).
- **Text analysis** — word/line/character statistics and top-word frequencies.
- **Host introspection** — platform, architecture, Python version, CPU count.
- **Safe arithmetic** — an AST-walking evaluator (no `eval`) with a whitelist of
  operators and `math` functions.
- **Resources and prompts** — environment/sandbox resources and reusable prompts.
- **Two transports** — `stdio` (default) for local clients and `streamable-http`
  for remote/networked use, selectable with environment variables.
- **Typed, tested, documented** — full type hints, docstrings on every tool, and
  a pytest suite covering both the tools and the registration surface.

## Requirements

- Python **3.13+**
- [uv](https://docs.astral.sh/uv/) (recommended) — or plain `pip`

## Quick start

```bash
# from this directory
uv sync                 # create .venv and install dependencies

# run the server over stdio (default)
uv run python-mcp-server
# ...or, equivalently:
uv run python -m python_mcp_server
```

### Streamable-HTTP instead of stdio

```bash
MCP_TRANSPORT=http MCP_HOST=127.0.0.1 MCP_PORT=8000 uv run python-mcp-server
# then connect an MCP client to http://127.0.0.1:8000/mcp
```

## Configuration

All settings are read from the environment:

| Variable | Default | Meaning |
| --- | --- | --- |
| `MCP_TRANSPORT` | `stdio` | `stdio` or `http`/`streamable-http` |
| `MCP_HOST` | `127.0.0.1` | Bind host for the HTTP transport |
| `MCP_PORT` | `8000` | Bind port for the HTTP transport |
| `MCP_STATELESS_HTTP` | `false` | Run HTTP without per-session state |
| `MCP_JSON_RESPONSE` | `false` | Answer with JSON instead of SSE streams |
| `MCP_ALLOWED_ROOTS` | current directory | `os.pathsep`-separated sandbox roots |

`MCP_ALLOWED_ROOTS` uses the platform path separator (`;` on Windows, `:` elsewhere):

```bash
# Windows
set MCP_ALLOWED_ROOTS=C:\work;C:\notes
# POSIX
export MCP_ALLOWED_ROOTS=/home/me/work:/home/me/notes
```

## Tools

| Tool | Signature | Purpose |
| --- | --- | --- |
| `read_text_file` | `(path, max_bytes=64000, encoding="utf-8")` | Read a bounded text file under a sandbox root |
| `list_directory` | `(path=".", recursive=False, include_hidden=False, max_entries=1000)` | List files and folders under a sandbox root |
| `search_text` | `(pattern, path=".", regex=False, ignore_case=False, max_matches=200, max_file_bytes=1000000)` | Find a literal or regex pattern across files |
| `analyze_text` | `(text, top_n=10)` | Word/line/character statistics and top words |
| `system_info` | `()` | Host, architecture, Python version, working directory |
| `evaluate_expression` | `(expression)` | Safely evaluate arithmetic such as `sqrt(2) * pi` |

### Example invocations

```jsonc
// read_text_file
{ "path": "src/app.py", "max_bytes": 4000 }

// search_text
{ "pattern": "TODO", "path": "src", "ignore_case": true }

// analyze_text
{ "text": "the quick brown fox jumps over the lazy dog", "top_n": 3 }

// evaluate_expression
{ "expression": "sqrt(2) * (3 + 4)" }
```

## Resources

- `resource://system/info` — host and Python environment as JSON.
- `resource://workspace/roots` — the sandbox roots as a JSON array.
- `resource://server/guide` — a short Markdown usage guide.

## Prompts

- `summarize_file(path)` — read a file and summarise it.
- `review_search_hits(pattern, path=".")` — group and triage search matches.

## Security model

Every path passed to a filesystem tool is resolved through `Workspace.resolve`,
which rejects anything outside `MCP_ALLOWED_ROOTS` with a `PathAccessError`.
The evaluator in `evaluate_expression` never calls `eval`: it parses to an AST and
walks a whitelist, rejecting attribute access, lambdas, comprehensions, imports,
and calls to non-whitelisted functions. Tools bound their output
(`max_bytes`, `max_matches`, `max_entries`) so a single call cannot exhaust memory.

## Testing

```bash
uv run pytest            # run the suite
uv run pytest -q         # quiet
```

The suite covers truncation, sandbox escapes, recursive listing, literal/regex
search, text statistics, evaluator rejections, the `system_info` tool (via a stub
`Context`), and the registered tools/resources/prompts.

## Client configuration

### stdio (Claude Desktop / VS Code / Cursor)

```jsonc
{
  "mcpServers": {
    "python-mcp-server": {
      "command": "uv",
      "args": ["--directory", "C:/Users/cbert/Projects/native-gui-rs/tools/python-mcp-server", "run", "python-mcp-server"],
      "env": { "MCP_ALLOWED_ROOTS": "C:/Users/cbert/Projects" }
    }
  }
}
```

### Streamable-HTTP

Start the server with `MCP_TRANSPORT=http` and point the client at
`http://127.0.0.1:8000/mcp`.

### MCP Inspector

The Inspector ships in the `mcp[cli]` extra (which pulls in `cryptography`):

```bash
uv add "mcp[cli]"
uv run mcp dev src/python_mcp_server/server.py
```

On hosts without a `cryptography` wheel (for example Windows ARM64 at some
releases) the extra cannot be installed; drive the server with the bundled
stdio smoke script instead:

```bash
uv run python scripts/smoke_stdio.py
```

## Troubleshooting

- **`ModuleNotFoundError: mcp.server.fastmcp`** — you have `mcp` 2.x installed;
  this server targets the FastMCP API from 1.x, so keep `mcp>=1.9,<2`.
- **`cryptography` fails to build from source** — on Windows ARM64 there is no
  wheel for some releases; `pyproject.toml` pins `cryptography==46.0.0`, which
  ships `win_arm64` wheels. Relax the pin on hosts that have a wheel.
- **`PathAccessError`** — the path is outside `MCP_ALLOWED_ROOTS`; widen the
  variable to include it.
- **Stdio clients show nothing** — logs go to **stderr** (via `logging` and MCP
  `Context`), never stdout, so the JSON-RPC stream stays clean.

## Project layout

```
src/python_mcp_server/
  __init__.py     package entry point (main)
  __main__.py     python -m python_mcp_server
  config.py       environment-driven ServerConfig
  security.py     Workspace path sandbox
  workspace.py    process-wide active Workspace
  models.py       Pydantic response models
  server.py       FastMCP instance, registration, transport selection
  resources.py    MCP resources
  prompts.py      MCP prompts
  tools/
    files.py      read_text_file, list_directory, search_text
    text.py       analyze_text
    system.py     system_info (Context logging)
    calc.py       evaluate_expression
tests/
  test_tools.py   tool, sandbox, and registration tests
```
