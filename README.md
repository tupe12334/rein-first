# rein-first

An agent hook that asks your agent one question before the agent asks you one: do you really need the user, or can a rein program do it?

- The first call of `AskUserQuestion` or `WrapUp` is blocked. The agent gets a message that sends it to the rein programs.
- If the agent calls again, the call passes and you get the question.
- The blocker resets 30 minutes after the block. Each session and each subagent has its own blocker.

If the hook fails, the call passes. The hook never locks the agent out.

## Install

```sh
cargo install --git https://github.com/tupe12334/rein-first
```

Add the hook to `~/.claude/settings.json`:

```json
{
  "hooks": {
    "PreToolUse": [
      {
        "matcher": "WrapUp|AskUserQuestion",
        "hooks": [{ "type": "command", "command": "rein-first" }]
      }
    ]
  }
}
```

The hook reads and answers through [polyhook](https://github.com/polyhook/polyhook). It matches only the two tool names above.

## License

MIT or Apache-2.0, at your option.
