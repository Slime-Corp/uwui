#!/usr/bin/env bash
# Runs uwui's desktop host's example, `application`, in one compositor of the series, headless, and
# writes what it found: Yuna, sway, KWin, Mutter, Niri, or X11 through Xvfb. CI's `compositors` workflow runs
# it for each, side by side.
#
#     nix develop .#compositors -c scripts/compositors.sh yuna|sway|kwin|mutter|niri|x11
#
# On an output of 1920 by 1080 logical pixels, at 240 Hz where the compositor allows it, it lists the
# compositor's protocols (`wayland-info`); runs the example at rest, typed into, and reads who draws its
# bar and how its cursor is set; hides it while a timer of its own waits; loses its device and its
# surface; copies and pastes between two of it; writes in it through an input method that a test
# drives, where the compositor takes one; where uwui draws the bar, moves, resizes, maximizes, restores,
# minimizes and closes the window by it; reads it and uses it as a screen reader does; then reads the
# window's scale on an output at a fractional scale. In Niri, it runs only what the system does with the
# window: its own that chooses a file, and a token that brings it to the front. What it observes must match the compositor's column
# of docs/platforms.md, or it fails. Its report and logs go to target/compositors/<compositor>/; drawn
# with lavapipe, on a session bus of its own.
set -euo pipefail
cd "$(dirname "$0")/.."

name=${1:-}
case "$name" in
    yuna | sway | kwin | mutter | niri | x11) ;;
    *)
        echo "usage: scripts/compositors.sh yuna|sway|kwin|mutter|niri|x11" >&2
        exit 2
        ;;
esac
: "${SLIME_COMPOSITORS:?run this script in the shell of the series: nix develop .#compositors}"
# Niri on a developer's machine may be the session's own, which a second one must not touch.
if [ "$name" = niri ] && [ -z "${CI:-}" ]; then
    echo "Niri runs in CI alone: gh workflow run compositors.yml --ref <branch>" >&2
    exit 2
fi
unset VK_LOADER_DRIVERS_SELECT VK_LOADER_DRIVERS_DISABLE

# A session bus of its own, which activates no service: KWin and Mutter give their input there,
# and nothing reaches the desktop's.
if [ -z "${SLIME_COMPOSITORS_BUS:-}" ]; then
    bus=$(mktemp -d)
    trap 'rm -rf "$bus"' EXIT
    cat >"$bus/session.conf" <<CONF
<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN"
 "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig>
  <type>session</type>
  <listen>unix:tmpdir=$bus</listen>
  <auth>EXTERNAL</auth>
  <policy context="default">
    <allow send_destination="*" eavesdrop="true"/>
    <allow eavesdrop="true"/>
    <allow own="*"/>
  </policy>
</busconfig>
CONF
    status=0
    SLIME_COMPOSITORS_BUS=$bus dbus-run-session --config-file="$bus/session.conf" -- "$0" "$@" ||
        status=$?
    exit "$status"
fi

report=target/compositors/$name
rm -rf "$report"
mkdir -p "$report"
observations=$report/observations.txt
work=$(mktemp -d)
compositor_pid=
host_pid=
input_pid=
method_pid=
# Stops the input's servers, then the compositor, each by its own pid, killed if it has not ended
# within 10 s.
stop_compositor() {
    for pid in $input_pid $method_pid $compositor_pid $host_pid; do
        kill "$pid" 2>/dev/null || true
        for _ in $(seq 100); do
            kill -0 "$pid" 2>/dev/null || break
            sleep 0.1
        done
        kill -KILL "$pid" 2>/dev/null || true
        wait "$pid" 2>/dev/null || true
    done
    input_pid= method_pid= compositor_pid= host_pid=
}
trap 'stop_compositor; rm -rf "$work"' EXIT

step() { printf '\n==> %s: %s\n' "$name" "$*"; }
# Writes an observation, which the report and the comparison read.
observe() { echo "$1: $2" | tee -a "$observations"; }

# Reads and uses the example as a screen reader does, through AT-SPI.
screen_reader() {
    step "The example read and used through AT-SPI"
    run UWUI_FRAME_SHADOW=1 timeout -k 10 180 scripts/screen-reader-check.sh \
        target/debug/examples/application >"$report/screen-reader.txt" 2>&1 ||
        { cat "$report/screen-reader.txt"; exit 1; }
    observe "Screen readers" \
        "read and used, $(sed -n 's/^boxes: //p' "$report/screen-reader.txt")"
}

step "Build"
cargo build --locked -p uwui-desktop --example application
cargo test --locked --no-run -p uwui-desktop --test rest
# With its host named, here and where they run: alone, the layer asks other features of a few crates,
# and the screen readers' adapter would be built twice.
cargo test --locked --no-run -p uwui-desktop -p uwui-windowing --test x11 --test x11_clipboard

# The compositor's output: 1920 by 1080 logical pixels, refreshing at 240 Hz where it can.
# Starts the compositor at the scale given, and sets the environment through which programs reach
# it; its own files go to the work directory, never the user's. KWin, which starts its input method
# itself, is given the program that a second argument names.
start_compositor() {
    local scale=$1 method=${2:-}
    stop_compositor
    rm -rf "$work/runtime" "$work/home"
    mkdir -m 700 "$work/runtime"
    mkdir -p "$work/home"
    export XDG_RUNTIME_DIR=$work/runtime
    export XDG_CONFIG_HOME=$work/home/config XDG_DATA_HOME=$work/home/data
    export XDG_STATE_HOME=$work/home/state XDG_CACHE_HOME=$work/home/cache
    unset WAYLAND_DISPLAY DISPLAY SLIME_COMPOSITOR_INPUT SLIME_INPUT_METHOD
    # KWin and Mutter draw with EGL on the CPU, as on CI's runners, which have no GPU. nixpkgs'
    # loader of EGL finds the system's drivers in /run/opengl-driver on NixOS, and none elsewhere:
    # there it is given nixpkgs' Mesa, which, given on NixOS, would mix with the system's.
    local egl=(env LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe)
    [ -d /run/opengl-driver/share/glvnd/egl_vendor.d ] ||
        egl+=(__EGL_VENDOR_LIBRARY_FILENAMES="$SLIME_MESA_EGL")
    local log=$report/compositor-$scale${method:+-method}.log socket=slime-series
    case "$name" in
        yuna)
            # Floating, a window opens at the size that it asks, as in Mutter, rather than in a
            # column. Its Xwayland takes a display in the system's /tmp/.X11-unix, which no option
            # turns off, and frees it as Yuna ends.
            yuna --headless --agent-seat --floating --output "1920x1080@240,$scale" >"$log" 2>&1 &
            ;;
        sway)
            # No Xwayland, which would write into the system's /tmp/.X11-unix.
            printf 'output HEADLESS-1 mode --custom 1920x1080@240Hz scale %s\nxwayland disable\n' \
                "$scale" >"$work/sway.config"
            WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman \
                sway -c "$work/sway.config" >"$log" 2>&1 &
            ;;
        kwin)
            # Without one, KWin 6.8 takes clients and shows them nothing, saying so to no one.
            [ -w /dev/udmabuf ] || [ -n "$(find /dev/dri -name 'renderD*' 2>/dev/null)" ] || {
                echo "KWin draws nothing without a render device: neither /dev/udmabuf nor /dev/dri" >&2
                exit 1
            }
            # Its virtual output refreshes at 60 Hz, which neither an option nor a custom mode of
            # its settings changes. `--scale` is lost to the output's settings, which KWin writes
            # at its first start: they are given the scale, and KWin started again.
            local kwin=("${egl[@]}" kwin_wayland --virtual --socket $socket --width 1920 --height 1080
                --no-lockscreen ${method:+--inputmethod "$method"})
            if [ "$scale" != 1 ]; then
                "${kwin[@]}" >"$log" 2>&1 &
                compositor_pid=$!
                for _ in $(seq 100); do
                    [ -s "$XDG_CONFIG_HOME/kwinoutputconfig.json" ] && break
                    sleep 0.1
                done
                stop_compositor
                python3 -I -c 'import json, sys
path, scale = sys.argv[1], float(sys.argv[2])
settings = json.load(open(path))
for section in settings:
    if section["name"] == "outputs":
        for output in section["data"]:
            output["scale"] = scale
json.dump(settings, open(path, "w"), indent=4)' "$XDG_CONFIG_HOME/kwinoutputconfig.json" "$scale"
            fi
            "${kwin[@]}" >>"$log" 2>&1 &
            ;;
        mutter)
            # Its settings in memory, never in the user's dconf.
            "${egl[@]}" GSETTINGS_BACKEND=memory mutter --no-x11 --headless \
                --virtual-monitor 1920x1080@240 --wayland-display $socket >"$log" 2>&1 &
            ;;
        niri)
            # Niri has no output without a screen: it runs in a window that fills sway's.
            printf 'output HEADLESS-1 mode --custom 1920x1080@240Hz\nxwayland disable\ndefault_border none\n' \
                >"$work/host.config"
            WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman \
                sway -c "$work/host.config" >"$report/host-$scale.log" 2>&1 &
            host_pid=$!
            for _ in $(seq 100); do
                [ -S "$work/runtime/wayland-1" ] && break
                sleep 0.1
            done
            # Its corner at the top left opens its overview, where no window takes the pointer: the tests begin there.
            printf '%s\n' "output \"winit\" { scale $scale; }" 'hotkey-overlay { skip-at-startup; }' \
                'gestures { hot-corners { off; }; }' >"$work/niri.kdl"
            WAYLAND_DISPLAY=wayland-1 "${egl[@]}" niri -c "$work/niri.kdl" >"$log" 2>&1 &
            socket=wayland-2
            ;;
        x11)
            # Xvfb gives no refresh rate, and no scale.
            Xvfb -displayfd 3 -screen 0 1920x1080x24 -nolisten tcp 3>"$work/display" >"$log" 2>&1 &
            ;;
    esac
    compositor_pid=$!
    for _ in $(seq 100); do
        if [ "$name" = x11 ]; then
            [ -s "$work/display" ] && break
        else
            # Yuna and sway name their socket themselves, `wayland-1`.
            [ "$name" = yuna ] || [ "$name" = sway ] &&
                socket=$(find "$work/runtime" -maxdepth 1 -name 'wayland-*' -type s -printf '%f\n' |
                    head -n 1)
            [ -S "$work/runtime/$socket" ] && break
        fi
        kill -0 "$compositor_pid" 2>/dev/null || break
        sleep 0.1
    done
    if [ "$name" = x11 ]; then
        [ -s "$work/display" ] || { cat "$log"; exit 1; }
        export DISPLAY=:$(cat "$work/display")
    else
        [ -S "$work/runtime/$socket" ] || { echo "$name did not start:"; cat "$log"; exit 1; }
        export WAYLAND_DISPLAY=$socket
    fi
    if [ "$name" = mutter ] && [ "$scale" != 1 ]; then
        gdctl set --logical-monitor --primary --monitor Meta-0 --scale "$scale" >>"$log" 2>&1
    fi
    # The first client may come before the compositor has made its output: wait until one shows.
    for _ in $(seq 100); do
        if [ "$name" = x11 ]; then
            xdotool getdisplaygeometry >/dev/null 2>&1 && break
        else
            wayland-info 2>/dev/null | grep -q "'wl_output'" && break
        fi
        sleep 0.1
    done
    # The input's server, which holds a keyboard and a pointer for the whole session.
    local input=$work/input.socket
    rm -f "$input"
    scripts/compositor-input.py serve "$name" "$input" >"$report/input-$scale.log" 2>&1 &
    input_pid=$!
    # Longer than the server waits for its devices, 10 s.
    for _ in $(seq 200); do
        [ -S "$input" ] && break
        kill -0 "$input_pid" 2>/dev/null || break
        sleep 0.1
    done
    [ -S "$input" ] || { echo "the input's server did not start:"; cat "$report/input-$scale.log"; exit 1; }
    export SLIME_COMPOSITOR_INPUT=$input
}

# Starts the input method that the tests drive (scripts/compositor-input.py), and sets the
# environment through which they reach it: a client of sway's; KWin's own, in a KWin started for it;
# Yuna's own, through its tools for agents.
start_method() {
    local socket=$work/method.socket log=$report/method.log
    local serve=("$PWD/scripts/compositor-input.py" method "$name" "$socket")
    if [ "$name" = kwin ]; then
        printf '#!%s\nexec %s >"%s" 2>&1\n' "$BASH" "${serve[*]@Q}" "$PWD/$log" >"$work/method"
        chmod +x "$work/method"
        start_compositor 1 "$work/method"
    else
        "${serve[@]}" >"$log" 2>&1 &
        method_pid=$!
    fi
    for _ in $(seq 200); do
        [ -S "$socket" ] && break
        sleep 0.1
    done
    [ -S "$socket" ] || { echo "the input method did not start:"; cat "$log"; exit 1; }
    export SLIME_INPUT_METHOD=$socket
}

# A program drawn with lavapipe, without the series' bus, as CI runs it.
run() {
    env -u DBUS_SESSION_BUS_ADDRESS VK_DRIVER_FILES="$SLIME_LAVAPIPE_ICD" SLIME_SERIES=$name "$@"
}
# The same with Vulkan's validation layer, any message of which fails the test.
run_validated() { run VK_ADD_LAYER_PATH="$SLIME_VULKAN_LAYERS" "$@"; }

# What the system does with the example's window: its own that chooses a file over it, and another program that brings it to the
# front.
system_windows() {
    # The window that chooses a file, which a portal of the test's own is asked for over the example's.
    run_validated timeout -k 10 120 cargo test --locked -p uwui-desktop --test rest -- --nocapture --exact \
        the_window_that_chooses_a_file_stands_on_the_programs_and_closes_with_it \
        2>"$report/application-file-dialog.log" | tee "$work/application-file-dialog.txt" ||
        { cat "$report/application-file-dialog.log"; exit 1; }
    observe "File dialog" \
        "$(sed -n 's/^\(test .* \.\.\. \)\{0,1\}file dialog: //p' "$work/application-file-dialog.txt")"
    # X11 has no compositor to give a token.
    [ "$name" != x11 ] || return 0
    # The example behind another program, whose token brings it to the front.
    run_validated timeout -k 10 120 cargo test --locked -p uwui-desktop --test rest -- --nocapture --exact \
        another_programs_token_brings_the_window_to_the_front \
        2>"$report/application-front.log" | tee "$work/application-front.txt" ||
        { cat "$report/application-front.log"; exit 1; }
    observe "Front" \
        "$(sed -n 's/^\(test .* \.\.\. \)\{0,1\}front: //p' "$work/application-front.txt")"
    # The example started again by that other program.
    run_validated timeout -k 10 120 cargo test --locked -p uwui-desktop --test rest -- --nocapture --exact \
        another_start_gives_what_it_was_given_to_the_first_which_comes_to_the_front \
        2>"$report/application-once.log" | tee "$work/application-once.txt" ||
        { cat "$report/application-once.log"; exit 1; }
    observe "One instance" \
        "$(sed -n 's/^\(test .* \.\.\. \)\{0,1\}one instance: //p' "$work/application-once.txt")"
    # A notification of the system's pressed while that other program has the keyboard, on a server of the test's own.
    run_validated timeout -k 10 120 cargo test --locked -p uwui-desktop --test rest -- --nocapture --exact \
        a_notification_pressed_names_its_button_and_brings_the_window_to_the_front \
        2>"$report/application-notification.log" | tee "$work/application-notification.txt" ||
        { cat "$report/application-notification.log"; exit 1; }
    observe "Notification" \
        "$(sed -n 's/^\(test .* \.\.\. \)\{0,1\}notification: //p' "$work/application-notification.txt")"
    # The example's icon pressed while that other program has the keyboard, in a bar of the test's own, the example without a window.
    run_validated timeout -k 10 120 cargo test --locked -p uwui-desktop --test rest -- --nocapture --exact \
        a_program_stays_without_a_window_while_its_icon_shows \
        2>"$report/application-tray.log" | tee "$work/application-tray.txt" ||
        { cat "$report/application-tray.log"; exit 1; }
    observe "Tray" \
        "$(sed -n 's/^\(test .* \.\.\. \)\{0,1\}tray: //p' "$work/application-tray.txt")"
}

# Ends the run by what it observed against the table.
compared() {
    stop_compositor
    step "Compared with docs/platforms.md"
    scripts/compositors.py compare docs/platforms.md "$name" "$observations" | tee "$report/compared.txt"
}

start_compositor 1

step "Protocols"
if [ "$name" = x11 ]; then
    echo "X11 has no protocols of Wayland's: wayland-info lists none" >"$report/protocols.txt"
else
    wayland-info >"$report/protocols.txt"
    scripts/compositors.py protocols "$report/protocols.txt" | tee -a "$observations"
fi

# Niri runs in a window of another compositor's, and is not of the series but for this.
if [ "$name" = niri ]; then
    step "The example's window among the system's and other programs'"
    system_windows
    compared
    exit
fi

step "The example at rest, woken by the pointer, typed into, ended by a signal, its device and surface lost, several windows"
# X11's window, under Xvfb, has no window manager, and takes the keys as the window under the pointer.
# On Wayland, the test writes the example's protocol, logged with WAYLAND_DEBUG=client, on its
# standard error.
run_validated timeout -k 10 300 cargo test --locked -p uwui-desktop --test rest -- --nocapture --exact \
    the_application_rests_wakes_for_the_pointer_and_ends_on_a_signal \
    2>"$report/application.log" | tee "$work/application.txt" ||
    { cat "$report/application.log"; exit 1; }
observe "At rest" "pass"
observe "Keys" "$(sed -n 's/^keys: //p' "$work/application.txt")"
if [ "$name" = x11 ]; then
    # Xvfb has no window manager to draw a bar. Present tells each image shown where the driver
    # presents through it, which a software one does not, with RandR's period, which Xvfb does not
    # give: the test tells which.
    observe "Period told" "$(sed -n 's/^period: //p' "$work/application.txt")"
else
    observe "Cursor" "$(sed -n 's/^cursor: //p' "$work/application.txt")"
    # xdg-decoration's mode 2 is the server's side; elsewhere uwui draws the bar.
    if grep -q -E 'zxdg_toplevel_decoration_v1#[0-9]+\.configure\(2\)' "$report/application.log"; then
        observe "Bar" "the compositor's"
    elif grep -q 'zxdg_toplevel_decoration_v1' "$report/application.log"; then
        observe "Bar" "uwui's, the compositor's refused"
    else
        observe "Bar" "uwui's, no protocol"
    fi
    # The display's period that wp_presentation tells with each image shown, `presented`'s fourth
    # argument in nanoseconds, zero where the compositor does not know it.
    refresh=$(grep -m 1 -o -E 'wp_presentation_feedback#[0-9]+\.presented\([^)]*\)' \
        "$report/application.log" | cut -d, -f4 | tr -d ' ' || true)
    case "$refresh" in
        "") observe "Period told" "no image shown told" ;;
        0) observe "Period told" "none, measured from the signals" ;;
        *) observe "Period told" "$(awk -v nanos="$refresh" 'BEGIN { printf "%.3f ms", nanos / 1e6 }')" ;;
    esac
fi
# Its window minimized where the compositor does so, a timer ends and a thread's message comes: no frame.
run_validated timeout -k 10 120 cargo test --locked -p uwui-desktop --test rest -- --nocapture --exact \
    a_hidden_windows_tasks_run_without_a_frame \
    2>"$report/application-hidden.log" | tee "$work/application-hidden.txt" ||
    { cat "$report/application-hidden.log"; exit 1; }
observe "Hidden" "$(sed -n 's/^\(test .* \.\.\. \)\{0,1\}hidden: //p' "$work/application-hidden.txt")"
# Its device lost on purpose, then its surface, each drawn again; the fourth device lost ends it.
run_validated timeout -k 10 120 cargo test --locked -p uwui-desktop --test rest -- --nocapture --exact \
    the_application_draws_again_after_its_device_and_its_surface_are_lost \
    2>"$report/application-lost.log" | tee "$work/application-lost.txt" ||
    { cat "$report/application-lost.log"; exit 1; }
observe "Losses" "$(sed -n 's/^lost: //p' "$work/application-lost.txt")"
# The same losses while its window changes its size, alone and together.
run_validated timeout -k 10 120 cargo test --locked -p uwui-desktop --test rest -- --nocapture --exact \
    the_application_draws_again_after_losses_during_a_resize 2>"$report/application-lost-resized.log" ||
    { cat "$report/application-lost-resized.log"; exit 1; }
# Several windows: two at rest, the first closed while the second goes on, a third
# opened, a termination signal asked once for both; then the last window closed ending the run.
run_validated timeout -k 10 120 cargo test --locked -p uwui-desktop --test rest -- --nocapture \
    --test-threads=1 --exact several_windows_rest_close_one_by_one_and_end_on_one_question \
    the_last_window_closed_ends_the_run 2>"$report/application-windows.log" ||
    { cat "$report/application-windows.log"; exit 1; }
observe "Windows" "two at rest, closed one by one"
# A text copied and pasted between two programs, and whether the compositor keeps it once
# its program ended.
run_validated timeout -k 10 120 cargo test --locked -p uwui-desktop --test rest -- --nocapture --exact \
    a_text_is_copied_and_pasted_between_programs \
    2>"$report/application-clipboard.log" | tee "$work/application-clipboard.txt" ||
    { cat "$report/application-clipboard.log"; exit 1; }
observe "Clipboard" "$(sed -n 's/^clipboard: //p' "$work/application-clipboard.txt")"
# The desktop's preferences, on a bus and from a portal of the test's own: each change on the
# example's screen, the bar's buttons where the desktop places them, the last ones kept.
run_validated timeout -k 10 120 cargo test --locked -p uwui-desktop --test rest -- --nocapture --exact \
    the_desktops_preferences_reach_the_window_and_the_next_start \
    2>"$report/application-preferences.log" | tee "$work/application-preferences.txt" ||
    { cat "$report/application-preferences.log"; exit 1; }
observe "Preferences" \
    "$(sed -n 's/^\(test .* \.\.\. \)\{0,1\}preferences: //p' "$work/application-preferences.txt")"
system_windows
if [ "$name" != x11 ]; then
    # uwui's frame, its shadow forced on lavapipe: its margins, geometry, input and
    # opaque regions and its image's alpha, read in its protocol.
    run_validated timeout -k 10 120 cargo test --locked -p uwui-desktop --test rest -- --nocapture \
        --exact the_frame_gives_the_compositor_its_margins_regions_and_alpha 2>"$report/application-frame.log" |
        tee "$work/application-frame.txt" ||
        { cat "$report/application-frame.log"; exit 1; }
    observe "Frame" \
        "$(sed -n 's/^\(test .* \.\.\. \)\{0,1\}frame: //p' "$work/application-frame.txt")"
fi
if [ "$name" = x11 ]; then
    # X11's layer as another client sees it: its fullscreen hint not taken for a window manager's
    # where none runs, believed where one does, its pings answered, its start told ended, its
    # signal held while hidden, a present told across a resize, a Wayland compositor that does not
    # answer leaving it to X11; keys typed, composed from the tests' own compose file; each
    # cursor's shape as XFixes shows it; the scale of the X resources' `Xft.dpi`. One test at a
    # time: one covers the whole screen.
    run env -u WAYLAND_DISPLAY DESKTOP_STARTUP_ID='launcher "q" back\slash_TIME1234567890' \
        XCOMPOSEFILE="$PWD/crates/uwui-windowing/tests/compose/Compose" \
        timeout -k 10 120 cargo test --locked -p uwui-desktop -p uwui-windowing --test x11 -- --test-threads=1 \
        --nocapture 2>"$report/x11-layer.log" | tee "$work/x11-layer.txt" ||
        { cat "$report/x11-layer.log"; exit 1; }
    observe "Cursor" "$(sed -n 's/^\(test .* \.\.\. \)\{0,1\}cursor: //p' "$work/x11-layer.txt")"
    # X11's clipboard against another client, which the tests play: its forms, its long
    # texts in pieces, programs that leave or say nothing, a clipboard manager as the run ends.
    run env -u WAYLAND_DISPLAY timeout -k 10 120 cargo test --locked -p uwui-desktop -p uwui-windowing \
        --test x11_clipboard -- --test-threads=1 --nocapture 2>"$report/x11-clipboard.log" |
        tee "$report/x11-clipboard.txt" ||
        { cat "$report/x11-clipboard.log"; exit 1; }
    # The example at rest while another window is clicked, scrolled and typed Shift into.
    run_validated timeout -k 10 120 cargo test --locked -p uwui-desktop --test rest -- --nocapture --exact \
        the_application_rests_through_a_click_elsewhere 2>"$report/application-elsewhere.log" ||
        { cat "$report/application-elsewhere.log"; exit 1; }
    screen_reader
fi

# uwui's bar, where the compositor draws none: the window moved by its caption, resized
# by its corner, maximized, restored, minimized, then closed by its buttons.
if [ "$name" != x11 ]; then
    step "uwui's bar: the window moved, resized, maximized, restored, minimized and closed by it"
    run_validated timeout -k 10 120 cargo test --locked -p uwui-desktop --test rest -- --nocapture --exact \
        the_window_moves_resizes_maximizes_minimizes_and_closes_by_its_bar \
        2>"$report/application-bar.log" | tee "$work/application-bar.txt" ||
        { cat "$report/application-bar.log"; exit 1; }
    observe "Bar's parts" "$(sed -n 's/^bar: //p' "$work/application-bar.txt")"
fi

# An input method, which Mutter takes from GNOME Shell alone, and which X11's layer does
# not serve.
case "$name" in
    yuna | sway | kwin)
        step "The example written in through an input method, which a test drives"
        start_method
        run_validated timeout -k 10 120 cargo test --locked -p uwui-desktop --test rest -- --nocapture \
            --test-threads=1 --exact an_input_method_writes_in_a_field \
            a_composition_left_is_kept_and_nothing_of_it_comes_late \
            an_input_method_ends_and_another_comes a_field_that_takes_text_rests \
            2>"$report/application-method.log" | tee "$work/application-method.txt" ||
            { cat "$report/application-method.log" "$report/method.log" "$report"/compositor-*.log; exit 1; }
        observe "Input method" \
            "$(sed -n 's/^\(test .* \.\.\. \)\{0,1\}method: //p' "$work/application-method.txt" |
                paste -s -d ';' | sed 's/;/; /g')"
        ;;
esac

step "The window on an output at a fractional scale"
if [ "$name" = x11 ]; then
    # The layer's own test, above, sets `Xft.dpi` to 144.
    observe "Scale" "$(sed -n 's/^\(test .* \.\.\. \)\{0,1\}scale: //p' "$work/x11-layer.txt")"
else
    start_compositor 1.5
    run_validated timeout -k 10 120 cargo test --locked -p uwui-desktop --test rest -- --nocapture \
        --exact the_window_draws_at_the_scale_that_the_compositor_prefers \
        2>"$report/application-scaled.log" | tee "$work/application-scaled.txt" ||
        { cat "$report/application-scaled.log"; exit 1; }
    observe "Scale" "$(sed -n 's/^scale: //p' "$work/application-scaled.txt")"
    # At this scale, and in a frame whose margins uwui draws where the compositor draws none.
    screen_reader
fi
compared
