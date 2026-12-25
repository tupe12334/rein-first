# rein-first

An agent hook that asks your agent one question before the agent asks you one: do you really need the user, or can a rein program do it?

- The first call of `AskUserQuestion` or `WrapUp` is blocked. The agent gets a message that sends it to the rein programs.
- A turn whose final reply asks you in plain text, such as "may I push?", is blocked the same way. Only English questions that start like "may I", "shall I" or "want me to" count.
- If the agent asks again, it passes and you get the question.
- The hook never approves an action. It never answers a permission prompt.
- The blocker resets 30 minutes after the block. Each session and each subagent has its own blocker.

If the hook fails, the call passes. The hook never locks the agent out.

## Install

```sh
cargo install --git https://github.com/tupe12334/rein-first
```

Add both hooks to `~/.claude/settings.json`:

```json
{
  "hooks": {
    "PreToolUse": [
      {
        "matcher": "WrapUp|AskUserQuestion",
        "hooks": [{ "type": "command", "command": "rein-first" }]
      }
    ],
    "Stop": [{ "hooks": [{ "type": "command", "command": "rein-first" }] }]
  }
}
```

The hook reads and answers through [polyhook](https://github.com/polyhook/polyhook). It reads only the two tool names above and the final reply of a turn.

## Use as a library

```toml
[dependencies]
polyhook = "0.2.1"
rein-first = { git = "https://github.com/tupe12334/rein-first", tag = "v0.4.0" }
```

```rust
fn main() {
    if let Err(e) = run() {
        eprintln!("my-hook: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let event = polyhook::read()?;
    if let Some(block) = rein_first::check(&event)? {
        polyhook::respond(&block)?;
    }
    Ok(())
}
```

`check` returns `None` when it has nothing to say. Print nothing then, so that the agent's own permission flow stays. If `check` returns an error, let the call pass.

For an example that uses the library, see [tupe-hooks](https://github.com/tupe12334/tupe-hooks).

## License

MIT or Apache-2.0, at your option.
