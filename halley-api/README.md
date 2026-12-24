# `halley-api`

`halley-api` is the supported Rust SDK for building launchers, panels,
automation, and other tools against the Halley compositor. It provides typed
commands and queries, semantic IDs and state types, structured errors, and
sequenced subscriptions with an initial snapshot.

```rust
use halley_api::{Client, EventTopic, WindowSelector};

fn main() -> halley_api::Result<()> {
    let client = Client::connect()?;
    client.focus_window(Some(WindowSelector::Latest), None)?;

    let mut subscription = client.subscribe([EventTopic::Windows])?;
    println!("{} windows already exist", subscription.initial.windows.len());
    for event in &mut subscription.events {
        println!("{:?}", event?);
    }
    Ok(())
}
```

See [`docs/api.md`](../docs/api.md) for the contract, operation list, event
semantics, and integration guidance.

For precise movement, `Client::move_window_by(direction, distance, selector, output)`
moves up to a positive number of Field units and stops at obstructions. It requires
`window-move-distance-v1`; the existing `move_window` method retains its behavior.

`Client::move_window_to(x, y, selector, output)` requests exact Field placement and
requires `window-move-to-v1`. Expanded-window movement follows the compositor's
`animations.window-move` settings, including when using existing move methods.

Optional `wayland-client` / `wayland-server` features expose surface-dismissal
protocol bindings. `test-support` provides semantic socket fixtures for consumer
tests without a direct private-IPC dependency. See [the changelog](CHANGELOG.md)
for independently versioned SDK releases.
