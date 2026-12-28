#!/usr/bin/env bash
set -euo pipefail

if [[ ! -d /tmp/.X11-unix ]]; then
    echo 'Missing X11 socket directory: run sudo install -d -m 1777 /tmp/.X11-unix' >&2
    exit 1
fi

# A private display and software renderer keep this off the user's desktop/GPU.
artifacts="$PWD/target/ci-xwayland"
mkdir -p "$artifacts/tmp"
# Unix socket paths are short: keep fixtures out of long checkout paths.
scratch=$(mktemp -d /tmp/hci.XXXXXX)
export TMPDIR="$scratch"
export XDG_RUNTIME_DIR="$scratch/runtime"
mkdir -m 700 "$XDG_RUNTIME_DIR"
export WAYLAND_DISPLAY=wayland-ci
export LIBGL_ALWAYS_SOFTWARE=1
export GALLIUM_DRIVER=llvmpipe
unset DISPLAY WAYLAND_SOCKET
weston_pid=''

cleanup() {
    status=$?
    if [[ -n "$weston_pid" ]]; then
        kill "$weston_pid" 2>/dev/null || true
        wait "$weston_pid" 2>/dev/null || true
    fi
    if (( status != 0 )); then
        mv "$scratch" "$artifacts/tmp/" || true
    else
        rm -rf "$scratch"
    fi
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

# Cargo reports the hashed executable; do not guess a target/debug/deps path.
export HALLEY_TEST_WINIT_SERVER
HALLEY_TEST_WINIT_SERVER=$(
    cargo test --locked --test nested_fullscreen_server --no-run --message-format=json |
        python3 -c '
import json, sys
paths = [m["executable"] for line in sys.stdin if (m := json.loads(line)).get("reason") == "compiler-artifact" and m["target"]["name"] == "nested_fullscreen_server" and m.get("executable")]
if len(paths) != 1:
    sys.exit("Cargo did not report exactly one nested test server")
print(paths[0])
'
)
test -x "$HALLEY_TEST_WINIT_SERVER"
cargo test --locked --test xwayland_disconnect --no-run

weston --backend=headless --renderer=gl --no-config --idle-time=0 \
    --width=1280 --height=720 --socket="$WAYLAND_DISPLAY" \
    --log="$artifacts/weston.log" > "$artifacts/weston-console.log" 2>&1 &
weston_pid=$!
for ((attempt = 0; attempt < 200; attempt++)); do
    if [[ -S "$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY" ]]; then
        break
    fi
    if ! kill -0 "$weston_pid" 2>/dev/null; then
        cat "$artifacts/weston.log" "$artifacts/weston-console.log"
        exit 1
    fi
    sleep 0.05
done
test -S "$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY"

# Keep an explicit, finite suite. Manual previews and toolkit tests stay manual.
cases=(
    steam_close::steam_shortcut_close_is_immediate_reversible_and_passes_input_to_survivors
    steam_close::steam_shortcut_close_preserves_main_and_native_advisory_close
    closing_x11_dialog_returns_real_x_focus_to_parent_before_mru_window
    disconnect_removes_live_and_hidden_x11_windows_preserving_native_windows
    parent_dialog_stacking_survives_focus_and_late_x11_parent_changes
    offscreen_pointer::offscreen_x11_capture_and_recenter_preserve_input_and_live_frames
    pointer_warp::touchpad_scroll_frames_include_only_scroll_events
    x11_fullscreen_negotiation::fullscreen_keeps_its_geometry_when_a_client_requests_an_old_video_mode
    x11_fullscreen_negotiation::fullscreen_off_on_with_the_same_buffer_does_not_freeze_partial_repaints
    x11_fullscreen_negotiation::windowed_game_has_an_ordinary_frame_and_refuses_minimize
    panels::a_launcher_fades_in_and_out_and_a_bar_stays_still
    workspaces::workspaces_hide_restore_and_receive_windows_on_one_output
    workspaces::others_learn_the_monitor_in_use_and_the_order_of_windows
    commands::events_say_what_is_on_screen
    window_movement::a_window_takes_the_view_along_at_the_edge
    workspaces::workspaces_have_names_and_each_monitor_its_own
    browse::windows_out_of_sight_come_here_and_go_back_where_they_were
    browse::the_search_is_edited_with_the_arrows_and_the_mouse
    carry::carried_windows_travel_come_down_and_go_back_where_they_were
    tiling::windows_share_the_monitor_and_get_their_own_places_back
    tiling::new_and_brought_windows_take_tiles_while_there_is_room
    tiling::windows_partly_out_of_view_are_tiled_and_others_come_when_chosen
    tiling::a_maximized_window_goes_straight_to_its_tile
    tiling::tiling_ends_with_the_last_window
    tiling::a_window_that_opened_as_a_tile_gets_a_size_of_its_own
    tiling::the_zoom_from_before_comes_back
    tiling::old_contents_fade_into_the_new_size
    tiling::a_brought_window_finds_its_way_back_from_any_tile
    tiling::a_tile_sent_back_to_another_monitor_lands_on_top_there
    tiling::a_dropped_window_comes_back_the_way_it_was
    tiling::a_sign_counts_the_windows_behind_the_tiles_and_gets_them_back
    tiling::tiles_step_back_for_a_window_that_covers_the_monitor
    tiling::a_new_window_floats_on_top_of_one_that_covers_the_monitor
    tiling::a_floating_window_glides_to_the_size_and_place_the_keys_give_it
    window_animations::windows_rise_and_sink
    window_animations::windows_unfold_and_fold
    carry::one_drawer_goes_along_to_the_monitor_in_use
    carry::carried_windows_come_down_on_what_covers_the_monitor
    fullscreen_multi_output::moving_the_mouse_to_a_monitor_focuses_what_was_used_there
    fullscreen_multi_output::alt_tab_stays_on_the_monitor_in_use
    decay::typing_decays_unused_windows_and_the_mouse_brings_them_back
)
available=$(cargo test --locked --test xwayland_disconnect -- --ignored --list)
for name in "${cases[@]}"; do
    # A renamed or missing test must fail instead of silently running zero tests.
    if ! grep -Fxq "$name: test" <<< "$available"; then
        echo "Selected XWayland test is missing: $name" >&2
        exit 1
    fi
    cargo test --locked --test xwayland_disconnect "$name" \
        -- --ignored --exact --test-threads=1 --nocapture 2>&1 |
        tee -a "$artifacts/tests.log"
done
