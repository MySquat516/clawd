// Clawd – a tiny Claude Code buddy that wanders around your Mac desktop.
//
//   Build:  ./build.sh        (needs the Xcode Command Line Tools)
//   Start:  open Clawd.app
//
// Everything lives in this one file: the pixel art, a small "brain",
// physics (gravity, throwing, walking along window title bars) and the
// menu bar item. User-facing text is German.
//
// Hidden flags:  --debug                 log what every Clawd is doing
//                --spawn-at <x>,<y>      let the first Clawd drop in at this point
//                --selftest              run every menu command once, then quit
//                --unittest              check the Claude Code logic, then quit
//                --claude-hooks an|aus|status   let Claude Code tell Clawd what it does (or not)
//                --hook                  used by those hooks: reads one event on stdin, passes it on
//                --login-item on|off|status   start Clawd at login (or not), then quit
//                --render-sheet <png>    draw all poses into an image, then quit
//                --render-iconset <dir>  write the app icon PNGs, then quit

import AppKit
import CoreGraphics
import QuartzCore
import ServiceManagement

// MARK: - Debug log

let debugMode = CommandLine.arguments.contains("--debug")

func debugLog(_ message: @autoclosure () -> String) {
    guard debugMode else { return }
    let line = String(format: "[%9.2f] ", CACurrentMediaTime()) + message() + "\n"
    FileHandle.standardOutput.write(Data(line.utf8))
}

// MARK: - Settings (remembered between launches)

enum Settings {
    private static var store: UserDefaults { .standard }

    static var petCount: Int {
        get { store.object(forKey: "petCount") as? Int ?? 1 }
        set { store.set(newValue, forKey: "petCount") }
    }
    static var unit: CGFloat {
        get { CGFloat(store.object(forKey: "unit") as? Double ?? 5) }
        set { store.set(Double(newValue), forKey: "unit") }
    }
    static var walkOnWindows: Bool {
        get { store.object(forKey: "walkOnWindows") as? Bool ?? true }
        set { store.set(newValue, forKey: "walkOnWindows") }
    }
    static var thoughtBubbles: Bool {
        get { store.object(forKey: "thoughtBubbles") as? Bool ?? true }
        set { store.set(newValue, forKey: "thoughtBubbles") }
    }
    static var followClaude: Bool {
        get { store.object(forKey: "followClaude") as? Bool ?? true }
        set { store.set(newValue, forKey: "followClaude") }
    }
}

/// "Open at login", the official way: Clawd shows up under System Settings → General → Login Items.
enum LoginItem {
    static var isEnabled: Bool { SMAppService.mainApp.status == .enabled }

    static var statusText: String {
        switch SMAppService.mainApp.status {
        case .enabled: return "an"
        case .notRegistered, .notFound: return "aus"   // .notFound = never registered so far
        case .requiresApproval: return "wartet auf Freigabe (Systemeinstellungen → Allgemein → Anmeldeobjekte)"
        @unknown default: return "unbekannt"
        }
    }

    static func set(_ on: Bool) throws {
        if on {
            try SMAppService.mainApp.register()
        } else {
            try SMAppService.mainApp.unregister()
        }
    }
}

// MARK: - Pixel art

enum Eyes { case open, half, closed, happy, wide }

/// One frame of Clawd, described in grid units.
struct Pose: Equatable {
    var lift = 2                 // gap between the body's underside and the ground
    var legs = [2, 2, 2, 2]      // leg lengths, left to right
    var leftArmUp = false
    var rightArmUp = false
    var eyes = Eyes.open
    var lookX = 0                // -1 left, 0 ahead, 1 right
    var lookY = 0                // -1 up, 0 ahead, 1 down
    var shadow = true
}

enum Art {
    // Clawd is the little creature from Claude Code's welcome screen:
    //
    //      ▐▛███▜▌        a 12 × 8 body with two eyes,
    //     ▝▜█████▛▘       stubby arms on the sides
    //       ▘▘ ▝▝         and four short legs.
    //
    // The canvas is 20 × 13 units; Clawd stands on row 12.
    static let canvasW = 20
    static let canvasH = 13
    static let groundRow = 12
    static let margin = 1
    static let legColumns = [4, 6, 11, 13]

    static let orange = NSColor(srgbRed: 215 / 255, green: 119 / 255, blue: 87 / 255, alpha: 1)
    static let ink = NSColor(srgbRed: 0.07, green: 0.06, blue: 0.05, alpha: 1)
    static let pink = NSColor(srgbRed: 0.97, green: 0.40, blue: 0.47, alpha: 1)
    static let heartRows = [".##.##.", "#######", "#######", ".#####.", "..###..", "...#..."]

    static func canvasSize(unit u: CGFloat) -> NSSize {
        NSSize(width: CGFloat(canvasW) * u, height: CGFloat(canvasH) * u)
    }

    /// Draws Clawd into the current graphics context, which must be flipped (y grows downwards).
    /// With `punchEyes` the eyes are cut out instead of painted (used for the menu bar icon).
    static func draw(_ p: Pose, unit u: CGFloat, at o: CGPoint = .zero, punchEyes: Bool = false) {
        func cell(_ x: Int, _ y: Int, _ w: Int = 1, _ h: Int = 1,
                  _ op: NSCompositingOperation = .sourceOver) {
            NSRect(x: o.x + CGFloat(margin + x) * u, y: o.y + CGFloat(y) * u,
                   width: CGFloat(w) * u, height: CGFloat(h) * u).fill(using: op)
        }
        let top = groundRow - p.lift - 8

        if p.shadow {
            NSColor(white: 0, alpha: 0.22).setFill()
            let w = 13 * u, h = max(2, 1.4 * u)
            NSBezierPath(ovalIn: NSRect(x: o.x + CGFloat(margin + 9) * u - w / 2,
                                        y: o.y + CGFloat(groundRow) * u - h / 2,
                                        width: w, height: h)).fill()
        }

        orange.setFill()
        for (i, x) in legColumns.enumerated() where p.legs[i] > 0 {
            cell(x, top + 8, 1, p.legs[i])
        }
        cell(3, top, 12, 8)
        if p.leftArmUp { cell(1, top + 2, 2, 2); cell(1, top + 1) } else { cell(1, top + 4, 2, 2) }
        if p.rightArmUp { cell(15, top + 2, 2, 2); cell(16, top + 1) } else { cell(15, top + 4, 2, 2) }

        let op: NSCompositingOperation = punchEyes ? .copy : .sourceOver
        (punchEyes ? NSColor.clear : ink).setFill()
        let lx = 5 + p.lookX, rx = 12 + p.lookX, ey = top + 2 + p.lookY
        switch p.eyes {
        case .open:
            cell(lx, ey, 1, 2, op); cell(rx, ey, 1, 2, op)
        case .half:
            cell(lx, ey + 1, 1, 1, op); cell(rx, ey + 1, 1, 1, op)
        case .closed:
            cell(lx - 1, ey + 1, 2, 1, op); cell(rx, ey + 1, 2, 1, op)
        case .happy:
            for (dx, dy) in [(-1, 1), (0, 0), (1, 1)] {
                cell(lx + dx, ey + dy, 1, 1, op); cell(rx + dx, ey + dy, 1, 1, op)
            }
        case .wide:
            cell(lx, ey - 1, 1, 3, op); cell(rx, ey - 1, 1, 3, op)
        }
    }

    /// A small pixel heart centred on `c` (y grows upwards).
    static func drawHeart(center c: CGPoint, cell s: CGFloat, alpha: CGFloat) {
        pink.withAlphaComponent(alpha).setFill()
        for (row, line) in heartRows.enumerated() {
            for (col, ch) in line.enumerated() where ch == "#" {
                NSRect(x: c.x + (CGFloat(col) - 3.5) * s, y: c.y + (2 - CGFloat(row)) * s,
                       width: s, height: s).fill(using: .sourceOver)
            }
        }
    }
}

// MARK: - Speech bubbles and little effects

enum Words {
    /// Claude Code's spinner, played forwards and back.
    static let spinner = ["·", "✢", "✳", "∗", "✻", "✽", "✻", "∗", "✳", "✢"]
    static let verbs = [
        "Clauding", "Pondering", "Noodling", "Moseying", "Meandering", "Musing",
        "Percolating", "Tinkering", "Cogitating", "Ruminating", "Marinating",
        "Puttering", "Mulling", "Schlepping", "Wibbling", "Vibing", "Brewing",
        "Spelunking", "Frolicking", "Simmering", "Combobulating", "Reticulating",
        "Baking", "Booping", "Concocting", "Conjuring", "Crunching", "Flibbertigibbeting",
        "Hatching", "Honking", "Scheming", "Wizarding",
        // and some in German, like "Liest…" and "Schreibt…"
        "Grübelt", "Tüftelt", "Knobelt", "Brütet", "Sinniert", "Werkelt", "Rätselt", "Wuselt",
        "Fuchst sich rein",
    ]
    static let greetings = [
        "Hallo!", "Hi!", "Moin!", "Na?", "Hey!",
        "Servus!", "Huhu!", "Na, du?", "Grüß dich!", "Hallöchen!", "Moin moin!", "Tach!", "Ahoi!",
    ]
    /// When Claude Code is done.
    static let done = ["Fertig!", "Geschafft!", "Erledigt!", "Tadaa!", "Fertig, schau mal!"]
    /// When Claude Code needs you (a question or a permission).
    static let calls = ["Claude braucht dich!", "Claude wartet auf dich!", "Du bist dran!", "Psst! Claude fragt was."]
    // Short reactions to what you do with him.
    static let clicked = ["Hihi!", "Das kitzelt!", "Hey, du!", "Juhu!", "Hehe!", "Oh, hallo!", "Kicher!"]
    static let woken = ["Gääähn…", "Bin wach!", "Hä? Was?", "Nur noch 5 Minuten…", "Ich hab nicht geschlafen!",
                        "Wo bin ich?"]
    static let lifted = ["Huch!", "Hui!", "Lass mich runter!", "Wohin geht’s?", "Ich kann fliegen!"]
    static let thrown = ["Wuiii!", "Juhuuu!", "Ich fliiiege!", "Huiii!"]
    static let landed = ["Uff!", "Autsch!", "Nochmal!", "Puh!", "Gelandet!", "Alles heil!"]

    static func spinnerFrame(at t: TimeInterval) -> String {
        spinner[Int(t * 9) % spinner.count]
    }
}

struct Bubble {
    let text: String
    let spinner: Bool
    let until: TimeInterval
}

struct Effect {
    enum Kind { case heart, zee, bang }
    let kind: Kind
    let born: TimeInterval
    let life: TimeInterval
    let dx: CGFloat, dy: CGFloat         // start, relative to the top of Clawd's head
    let drift: CGFloat, rise: CGFloat    // movement in points per second
}

enum OverlayArt {
    /// A thinking bubble's star gets a column as wide as its widest frame, so the bubble keeps its size.
    private static let starColumn: CGFloat = Words.spinner
        .map { NSAttributedString(string: $0 + " ", attributes: [.font: bubbleFont]).size().width }
        .max() ?? 0

    /// Where a bubble goes: centred over `anchor`, kept inside `bounds`, on whole points.
    static func bubbleRect(_ b: Bubble, anchor: CGPoint, bounds: CGRect) -> NSRect {
        let size = words(b.text, color: .black).size()
        let w = ceil(size.width + (b.spinner ? starColumn : 0)) + 18, h = ceil(size.height) + 8
        let x = min(max((anchor.x - w / 2).rounded(), bounds.minX + 4), bounds.maxX - w - 4)
        return NSRect(x: x, y: (anchor.y + 7).rounded(), width: w, height: h)
    }

    /// Where a thinking bubble's turning star goes, in front of its words.
    static func starRect(in bubble: NSRect) -> NSRect {
        NSRect(x: bubble.minX + 9, y: bubble.minY + 4, width: ceil(starColumn), height: bubble.height - 8)
    }

    /// One frame of the turning star, as Claude Code shows it.
    static func star(_ frame: String, at p: NSPoint) {
        NSAttributedString(string: frame, attributes: [.font: bubbleFont, .foregroundColor: Art.orange]).draw(at: p)
    }

    /// Hearts and the "!" rise from above the bubble, so they never cover its words.
    static func effectAnchor(_ anchor: CGPoint, above box: NSRect?) -> CGPoint {
        guard let box else { return anchor }
        return CGPoint(x: anchor.x, y: max(anchor.y, box.maxY + 2))
    }

    private static func words(_ text: String, color: NSColor) -> NSAttributedString {
        NSAttributedString(string: text, attributes: [.font: bubbleFont, .foregroundColor: color])
    }

    /// A speech bubble whose tail points down at `anchor` (y grows upwards). Returns where it went.
    /// `star` is the frame to draw in a thinking bubble; nil when a `StarView` turns it instead.
    @discardableResult
    static func bubble(_ b: Bubble, anchor: CGPoint, bounds: CGRect, star: String?, dark: Bool) -> NSRect {
        let fill = dark ? NSColor(srgbRed: 0.13, green: 0.12, blue: 0.11, alpha: 0.96)
                        : NSColor(white: 1, alpha: 0.97)
        let edge = dark ? NSColor(white: 1, alpha: 0.16) : NSColor(white: 0, alpha: 0.14)
        let textColor = dark ? NSColor(white: 0.93, alpha: 1) : NSColor(white: 0.12, alpha: 1)

        let rect = bubbleRect(b, anchor: anchor, bounds: bounds)
        let box = NSBezierPath(roundedRect: rect, xRadius: 9, yRadius: 9)
        let tx = min(max(anchor.x.rounded(), rect.minX + 11), rect.maxX - 11)
        let tip = NSBezierPath()
        tip.move(to: NSPoint(x: tx - 5, y: rect.minY + 1))
        tip.line(to: NSPoint(x: tx - 1, y: anchor.y + 1))
        tip.line(to: NSPoint(x: tx + 5, y: rect.minY + 1))
        tip.close()

        NSGraphicsContext.saveGraphicsState()
        let shadow = NSShadow()
        shadow.shadowColor = NSColor(white: 0, alpha: 0.28)
        shadow.shadowBlurRadius = 6
        shadow.shadowOffset = NSSize(width: 0, height: -1)
        shadow.set()
        fill.setFill()
        box.fill()
        tip.fill()
        NSGraphicsContext.restoreGraphicsState()

        edge.setStroke()
        box.lineWidth = 1
        box.stroke()
        fill.setFill()
        tip.fill()                               // hides the border where the tail joins
        let sides = NSBezierPath()
        sides.move(to: NSPoint(x: tx - 5, y: rect.minY))
        sides.line(to: NSPoint(x: tx - 1, y: anchor.y + 1))
        sides.line(to: NSPoint(x: tx + 5, y: rect.minY))
        sides.lineWidth = 1
        sides.stroke()

        let line = NSPoint(x: rect.minX + 9, y: rect.minY + 4)
        words(b.text, color: textColor).draw(at: NSPoint(x: line.x + (b.spinner ? starColumn : 0), y: line.y))
        if b.spinner, let star { self.star(star, at: line) }
        return rect
    }

    /// Hearts, sleepy z's and the surprised "!".
    static func effect(_ e: Effect, anchor: CGPoint, now: TimeInterval, unit: CGFloat) {
        let age = now - e.born
        let t = CGFloat(age / e.life)
        guard t >= 0, t <= 1 else { return }
        let alpha: CGFloat = t < 0.6 ? 1 : max(0, 1 - (t - 0.6) / 0.4)
        let p = CGPoint(x: anchor.x + e.dx + e.drift * CGFloat(age),
                        y: anchor.y + e.dy + e.rise * CGFloat(age))
        switch e.kind {
        case .heart:
            Art.drawHeart(center: CGPoint(x: p.x.rounded(), y: p.y.rounded()),
                          cell: max(2, (unit * 0.55).rounded()), alpha: alpha)
        case .zee:
            label("z", at: p, size: 12 + 8 * t, color: .white, alpha: alpha)
        case .bang:
            let pop: CGFloat = t < 0.15 ? 0.6 + t / 0.15 * 0.4 : 1
            label("!", at: p, size: 24 * pop, color: Art.orange, alpha: alpha)
        }
    }

    // Fonts are made once: creating one per frame is surprisingly expensive.
    private static let bubbleFont = NSFont.monospacedSystemFont(ofSize: 12, weight: .medium)
    private static let labelSize: CGFloat = 20
    private static let labelFont: NSFont = {
        let font = NSFont.systemFont(ofSize: labelSize, weight: .black)
        guard let rounded = font.fontDescriptor.withDesign(.rounded) else { return font }
        return NSFont(descriptor: rounded, size: labelSize) ?? font
    }()

    /// Draws a stroked letter centred on `p`; the size is reached by scaling the cached font.
    private static func label(_ s: String, at p: CGPoint, size: CGFloat, color: NSColor, alpha: CGFloat) {
        let text = NSAttributedString(string: s, attributes: [
            .font: labelFont,
            .foregroundColor: color.withAlphaComponent(alpha),
            .strokeColor: NSColor(white: 0.08, alpha: alpha),
            .strokeWidth: -4.0,
        ])
        let textSize = text.size()
        NSGraphicsContext.saveGraphicsState()
        let transform = NSAffineTransform()
        transform.translateX(by: p.x, yBy: p.y)
        transform.scale(by: size / labelSize)
        transform.concat()
        text.draw(at: NSPoint(x: -textSize.width / 2, y: -textSize.height / 2))
        NSGraphicsContext.restoreGraphicsState()
    }
}

// MARK: - Claude Code: what is Claude doing right now?

/// One step that Claude Code reports through a hook (see `Clawd --hook`).
/// Only these three fields are kept: prompts, file contents and commands never get here.
struct ClaudeEvent: Equatable {
    enum Kind: String { case prompt, toolStart, toolEnd, needsYou, idle, stop, sessionEnd }
    var kind: Kind
    var session: String
    var tool: String?

    init(kind: Kind, session: String, tool: String? = nil) {
        self.kind = kind
        self.session = session
        self.tool = tool
    }

    /// Reads the JSON that Claude Code hands a hook on stdin.
    init?(hookInput json: [String: Any]) {
        guard let name = json["hook_event_name"] as? String else { return nil }
        switch name {
        case "UserPromptSubmit": kind = .prompt
        case "PreToolUse": kind = .toolStart
        case "PostToolUse", "PostToolUseFailure": kind = .toolEnd
        case "Notification":
            if let type = json["notification_type"] as? String {
                kind = ["permission_prompt", "elicitation_dialog"].contains(type) ? .needsYou : .idle
            } else {
                let message = (json["message"] as? String ?? "").lowercased()
                kind = message.contains("permission") ? .needsYou : .idle
            }
        case "Stop": kind = .stop
        case "SessionEnd": kind = .sessionEnd
        default: return nil
        }
        session = json["session_id"] as? String ?? "?"
        tool = kind == .toolStart || kind == .toolEnd ? json["tool_name"] as? String : nil
    }

    /// What travels to the running Clawd (property-list types only).
    var userInfo: [String: String] {
        var info = ["kind": kind.rawValue, "session": session]
        if let tool { info["tool"] = tool }
        return info
    }

    init?(userInfo: [AnyHashable: Any]?) {
        guard let raw = userInfo?["kind"] as? String, let kind = Kind(rawValue: raw),
              let session = userInfo?["session"] as? String else { return nil }
        self.init(kind: kind, session: session, tool: userInfo?["tool"] as? String)
    }
}

/// Keeps track of every Claude Code session that is busy, waiting for you or done.
struct ClaudeWatch {
    enum Phase: Equatable { case thinking, tool(String), waiting }
    struct Session: Equatable { var phase: Phase; var last: TimeInterval }

    /// Claude Code sends no Stop when you press Esc, so a session that stays quiet this long is
    /// forgotten. Tools (a long build) and questions to you get more time.
    static let quietLimit: TimeInterval = 600
    static let busyLimit: TimeInterval = 1800

    private(set) var sessions: [String: Session] = [:]

    var isWorking: Bool { sessions.values.contains { $0.phase != .waiting } }
    var needsYou: Bool { sessions.values.contains { $0.phase == .waiting } }

    /// What the working session with the newest news is doing.
    var activity: Phase? {
        sessions.values.filter { $0.phase != .waiting }.max { $0.last < $1.last }?.phase
    }

    /// Returns true when a session has just finished its turn.
    @discardableResult
    mutating func apply(_ event: ClaudeEvent, now: TimeInterval) -> Bool {
        switch event.kind {
        case .prompt, .toolEnd:
            sessions[event.session] = Session(phase: .thinking, last: now)
        case .toolStart:
            let tool = event.tool ?? "?"
            sessions[event.session] = Session(phase: tool == "AskUserQuestion" ? .waiting : .tool(tool), last: now)
        case .needsYou:
            sessions[event.session] = Session(phase: .waiting, last: now)
        case .idle:
            break
        case .stop:
            sessions[event.session] = nil
            return true
        case .sessionEnd:
            sessions[event.session] = nil
        }
        return false
    }

    /// Forgets sessions that went quiet; returns true if any were dropped.
    @discardableResult
    mutating func prune(now: TimeInterval) -> Bool {
        let before = sessions.count
        sessions = sessions.filter { _, s in
            now - s.last <= (s.phase == .thinking ? Self.quietLimit : Self.busyLimit)
        }
        return sessions.count != before
    }

    /// The bubble's words for a tool; nil means "just thinking".
    static func verb(forTool tool: String) -> String? {
        switch tool {
        case "Read", "NotebookRead": return "Liest…"
        case "Edit", "MultiEdit", "Write", "NotebookEdit": return "Schreibt…"
        case "Bash": return "Führt Befehl aus…"
        case "Glob", "Grep": return "Sucht…"
        case "WebFetch", "WebSearch": return "Surft…"
        case "TodoWrite", "Task", "Agent": return "Plant…"
        default: return nil
        }
    }
}

/// The bridge between Claude Code's hooks and the running Clawd.
enum ClaudeHook {
    static let notification = Notification.Name("local.clawd.desktop-buddy.claude")
    /// Marks Clawd's own entries in Claude Code's settings, so only those are ever touched.
    static let marker = "# clawd-desktop-buddy"
    /// The hook events Clawd listens to, with the tool matcher each one needs.
    static let events: [(name: String, matcher: String?)] = [
        ("UserPromptSubmit", nil), ("PreToolUse", "*"), ("PostToolUse", "*"), ("PostToolUseFailure", "*"),
        ("Notification", nil), ("Stop", nil), ("SessionEnd", nil),
    ]

    /// `Clawd --hook`: passes one event on to the running Clawd and gets out of Claude's way.
    static func forward(_ data: Data) {
        guard let json = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any],
              let event = ClaudeEvent(hookInput: json) else { return }
        DistributedNotificationCenter.default().postNotificationName(
            notification, object: nil, userInfo: event.userInfo, deliverImmediately: true)
    }

    /// The shell command Claude Code runs. It still reads its input when Clawd is gone and never fails.
    static func command(executable: String) -> String {
        "if [ -x '\(executable)' ]; then '\(executable)' --hook 2>/dev/null; else cat > /dev/null; fi; exit 0 \(marker)"
    }

    /// `root` with Clawd's hooks added or removed; everything else stays exactly as it was.
    static func editedSettings(_ root: [String: Any], install: Bool, executable: String) -> [String: Any] {
        func isOurs(_ entry: [String: Any]) -> Bool { (entry["command"] as? String)?.contains(marker) ?? false }
        var hooks = root["hooks"] as? [String: Any] ?? [:]
        var changed = false
        for (name, value) in hooks {
            guard let groups = value as? [[String: Any]] else { continue }
            var kept: [[String: Any]] = []
            var touched = false
            for group in groups {
                if let entries = group["hooks"] as? [[String: Any]], entries.contains(where: isOurs) {
                    touched = true
                    let others = entries.filter { !isOurs($0) }
                    if !others.isEmpty {
                        var trimmed = group
                        trimmed["hooks"] = others
                        kept.append(trimmed)
                    }
                } else {
                    kept.append(group)
                }
            }
            if touched {
                changed = true
                hooks[name] = kept.isEmpty ? nil : kept
            }
        }
        if install {
            let entry: [String: Any] = ["type": "command", "command": command(executable: executable), "timeout": 5]
            for (name, matcher) in events {
                if let existing = hooks[name], !(existing is [[String: Any]]) { continue }   // not ours to fix
                var group: [String: Any] = ["hooks": [entry]]
                if let matcher { group["matcher"] = matcher }
                hooks[name] = (hooks[name] as? [[String: Any]] ?? []) + [group]
                changed = true
            }
        }
        guard changed else { return root }
        var result = root
        result["hooks"] = hooks.isEmpty ? nil : hooks
        return result
    }

    /// Pretty JSON like Claude Code's own settings file: 4 spaces, `"key": value`, sorted keys.
    static func jsonText(_ object: Any) throws -> String {
        let data = try JSONSerialization.data(withJSONObject: object,
                                              options: [.prettyPrinted, .sortedKeys, .withoutEscapingSlashes])
        let lines = String(decoding: data, as: UTF8.self).components(separatedBy: "\n")
        let indents = lines.map { line in line.prefix { $0 == " " }.count }
        let step = indents.filter { $0 > 0 }.min() ?? 4
        let key = try NSRegularExpression(pattern: #"^(\s*"(?:[^"\\]|\\.)*") : "#)
        let tidy = zip(lines, indents).map { line, indent -> String in
            let s = String(repeating: " ", count: indent / step * 4) + line.dropFirst(indent)
            return key.stringByReplacingMatches(in: s, range: NSRange(s.startIndex..., in: s), withTemplate: "$1: ")
        }
        return tidy.joined(separator: "\n") + "\n"
    }

    /// `~/.claude/settings.json`, or wherever `CLAUDE_CONFIG_DIR` points.
    static var settingsURL: URL {
        let custom = ProcessInfo.processInfo.environment["CLAUDE_CONFIG_DIR"].flatMap { $0.isEmpty ? nil : $0 }
        let dir = custom.map { URL(fileURLWithPath: ($0 as NSString).expandingTildeInPath) }
            ?? FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent(".claude")
        return dir.appendingPathComponent("settings.json")
    }

    /// Adds or removes Clawd's hooks. Keeps a backup and never writes a file it could not read.
    static func setInstalled(_ on: Bool, executable: String) throws {
        guard !executable.contains("'") else { throw CocoaError(.fileWriteInvalidFileName) }
        let url = settingsURL
        var root: [String: Any] = [:]
        var original: Data?
        if FileManager.default.fileExists(atPath: url.path) {
            let data = try Data(contentsOf: url)
            guard let object = try JSONSerialization.jsonObject(with: data) as? [String: Any] else {
                throw CocoaError(.fileReadCorruptFile, userInfo: [NSFilePathErrorKey: url.path])
            }
            root = object
            original = data
        } else if !on {
            return
        }
        let edited = editedSettings(root, install: on, executable: executable)
        if let original {
            if NSDictionary(dictionary: edited).isEqual(to: root) { return }
            try original.write(to: url.appendingPathExtension("clawd-backup"))
        } else {
            try FileManager.default.createDirectory(at: url.deletingLastPathComponent(),
                                                    withIntermediateDirectories: true)
        }
        try jsonText(edited).write(to: url, atomically: true, encoding: .utf8)
    }

    /// The hook events that currently call Clawd.
    static func installedEvents() -> [String] {
        guard let data = try? Data(contentsOf: settingsURL),
              let root = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any],
              let hooks = root["hooks"] as? [String: Any] else { return [] }
        return hooks.compactMap { name, value -> String? in
            let entries = (value as? [[String: Any]] ?? []).flatMap { $0["hooks"] as? [[String: Any]] ?? [] }
            return entries.contains { ($0["command"] as? String)?.contains(marker) ?? false } ? name : nil
        }.sorted()
    }
}

// MARK: - Windows

/// A borderless, transparent panel that floats above normal windows on every Space
/// and never takes the keyboard focus away from the app you are working in.
final class Panel: NSPanel {
    convenience init(size: NSSize, interactive: Bool) {
        self.init(contentRect: NSRect(origin: .zero, size: size),
                  styleMask: [.borderless, .nonactivatingPanel],
                  backing: .buffered, defer: false)
        isOpaque = false
        backgroundColor = .clear
        hasShadow = false
        level = .floating
        collectionBehavior = [.canJoinAllSpaces, .stationary, .ignoresCycle]
        hidesOnDeactivate = false
        isReleasedWhenClosed = false
        animationBehavior = .none
        becomesKeyOnlyIfNeeded = true
        ignoresMouseEvents = !interactive
    }

    override var canBecomeKey: Bool { false }
    override var canBecomeMain: Bool { false }
    override func constrainFrameRect(_ frameRect: NSRect, to screen: NSScreen?) -> NSRect { frameRect }
}

final class PetView: NSView {
    weak var pet: Pet?
    var unit: CGFloat = 5 { didSet { needsDisplay = true } }
    var pose = Pose() { didSet { if pose != oldValue { needsDisplay = true } } }

    override var isFlipped: Bool { true }
    override var isOpaque: Bool { false }
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

    override func draw(_ dirtyRect: NSRect) {
        Art.draw(pose, unit: unit)
    }

    override func mouseDown(with event: NSEvent) {
        if event.modifierFlags.contains(.control) {
            pet?.showMenu(event, in: self)
        } else {
            pet?.mouseDown()
        }
    }
    override func mouseDragged(with event: NSEvent) { pet?.mouseDragged() }
    override func mouseUp(with event: NSEvent) { pet?.mouseUp() }
    override func rightMouseDown(with event: NSEvent) { pet?.showMenu(event, in: self) }
}

final class OverlayView: NSView {
    private(set) var anchor = CGPoint.zero
    private(set) var bubble: Bubble?
    private(set) var effects: [Effect] = []
    private(set) var now: TimeInterval = 0
    private(set) var unit: CGFloat = 5
    /// A thinking bubble's star turns in a little view of its own, so the bubble
    /// (with its soft shadow) is drawn once instead of 9 times a second.
    private let star = StarView()

    override var isOpaque: Bool { false }
    static var draws = 0                                  // counted for the self-test

    override init(frame: NSRect) {
        super.init(frame: frame)
        star.isHidden = true
        addSubview(star)
    }

    required init?(coder: NSCoder) { nil }

    func show(bubble: Bubble?, effects: [Effect], anchor: CGPoint, now: TimeInterval, unit: CGFloat) {
        (self.bubble, self.effects, self.anchor, self.now, self.unit) = (bubble, effects, anchor, now, unit)
        needsDisplay = true
        if let bubble, bubble.spinner {
            star.frame = OverlayArt.starRect(in: OverlayArt.bubbleRect(bubble, anchor: anchor, bounds: bounds))
            star.isHidden = false
        } else {
            star.isHidden = true
        }
    }

    func turnStar(to frame: String) { star.glyph = frame }

    override func draw(_ dirtyRect: NSRect) {
        OverlayView.draws += 1
        let dark = effectiveAppearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
        let box = bubble.map { OverlayArt.bubble($0, anchor: anchor, bounds: bounds, star: nil, dark: dark) }
        let from = OverlayArt.effectAnchor(anchor, above: box)
        for effect in effects {
            OverlayArt.effect(effect, anchor: from, now: now, unit: unit)
        }
    }
}

/// The orange star turning in a thinking bubble: only this little square is redrawn as it turns.
final class StarView: NSView {
    static var draws = 0                                  // counted for the self-test
    var glyph = Words.spinner[0] { didSet { if glyph != oldValue { needsDisplay = true } } }

    override var isOpaque: Bool { false }

    override func draw(_ dirtyRect: NSRect) {
        StarView.draws += 1
        OverlayArt.star(glyph, at: .zero)
    }
}

// MARK: - Clawd himself

enum Ground: Equatable {
    case air
    case floor
    case window(CGWindowID)
}

enum Mood: String {
    case idle, walk, look, sit, sleep, think, wave, hop, fall, land, wake
    case ponder                                  // sits and thinks along while Claude Code works
}

@MainActor
final class Pet {
    static let overlaySize = NSSize(width: 220, height: 100)
    static let overlayBase: CGFloat = 16      // height of the head's top inside the overlay

    let id: Int
    unowned let world: World
    private let panel: Panel
    private let view = PetView()
    private let overlay: Panel
    private let overlayView = OverlayView()

    private(set) var unit: CGFloat
    private(set) var pos: CGPoint             // middle of the feet, in screen coordinates
    private var vel = CGVector.zero
    private(set) var ground = Ground.air
    private var groundRect: CGRect?

    private(set) var mood = Mood.fall
    private var moodUntil = TimeInterval.infinity
    private var holdSleep = false             // keep sleeping until something wakes us up
    private var awayNap = false               // asleep because nobody is at the computer
    private var dir: CGFloat = Bool.random() ? 1 : -1
    private var speed: CGFloat = 0
    private var walkPhase: CGFloat = 0
    private var walkOffEdge = false
    private var nextBlink: TimeInterval = 0
    private var blinkUntil: TimeInterval = 0
    private var lookX = 0
    private var lookY = 0
    private var nextLook: TimeInterval = 0
    private var nextZee: TimeInterval = 0
    private var bubble: Bubble?
    private var effects: [Effect] = []
    private var overlayKey = ""

    private enum ClaudeMode { case off, thinking, calling }
    private var claudeMode = ClaudeMode.off
    private var callWave = false
    private var callText = Words.calls[0]

    private var pressed = false
    private var dragging = false
    private var pressPoint = CGPoint.zero
    private var grab = CGVector.zero
    private var samples: [(t: TimeInterval, p: CGPoint)] = []

    var isAsleep: Bool { mood == .sleep || holdSleep }
    var bubbleText: String? { bubble?.text }
    var isOnWindow: Bool { if case .window = ground { return true } else { return false } }
    var isAirborne: Bool { ground == .air }

    /// How smooth Clawd needs to be right now: flying and hearts get 60 fps, strolling 30,
    /// standing around 20 – fewer frames mean less work for the Mac and the battery.
    var desiredFPS: Double {
        if pressed || dragging || ground == .air || effects.contains(where: { $0.kind != .zee }) { return 60 }
        if [.walk, .wave, .land, .hop, .wake].contains(mood) { return 30 }
        return 20
    }

    init(id: Int, world: World, unit: CGFloat, at start: CGPoint) {
        self.id = id
        self.world = world
        self.unit = unit
        self.pos = start
        panel = Panel(size: Art.canvasSize(unit: unit), interactive: true)
        overlay = Panel(size: Pet.overlaySize, interactive: false)
        view.frame = NSRect(origin: .zero, size: Art.canvasSize(unit: unit))
        view.unit = unit
        view.pet = self
        panel.contentView = view
        overlayView.frame = NSRect(origin: .zero, size: Pet.overlaySize)
        overlay.contentView = overlayView
        panel.setFrameOrigin(panelOrigin())
        panel.orderFrontRegardless()
    }

    // MARK: Every frame

    func tick(now: TimeInterval, dt: CGFloat) {
        if dragging {
            let m = world.mouse
            pos = CGPoint(x: m.x - grab.dx, y: m.y - grab.dy)
            record(now, m)
        } else if ground == .air {
            fly(now: now, dt: dt)
        } else {
            stickToGround(now: now)
            if ground != .air { behave(now: now, dt: dt) }
        }
        moveEyes(now: now)
        render(now: now)
    }

    // MARK: Physics

    private func fly(now: TimeInterval, dt: CGFloat) {
        vel.dy = max(vel.dy - 2300 * dt, -2600)
        vel.dx *= max(0, 1 - 0.7 * dt)
        let fromY = pos.y
        pos.x += vel.dx * dt
        pos.y += vel.dy * dt

        let vf = world.visibleFrame(near: pos)
        let half = 9 * unit
        if pos.x < vf.minX + half { pos.x = vf.minX + half; vel.dx = abs(vel.dx) * 0.5 }
        if pos.x > vf.maxX - half { pos.x = vf.maxX - half; vel.dx = -abs(vel.dx) * 0.5 }
        let ceiling = vf.maxY - 11 * unit
        if pos.y > ceiling, vel.dy > 0 { pos.y = ceiling; vel.dy *= -0.3 }

        guard vel.dy <= 0 else { return }
        if world.walkOnWindows,
           let ledge = world.scanner.landing(x: pos.x, from: fromY, to: pos.y, margin: 2 * unit) {
            pos.y = ledge.y
            land(on: .window(ledge.windowID), rect: world.scanner.rects[ledge.windowID], impact: -vel.dy, now: now)
        } else if pos.y <= vf.minY {
            pos.y = vf.minY
            land(on: .floor, rect: nil, impact: -vel.dy, now: now)
        }
    }

    private func land(on g: Ground, rect: CGRect?, impact: CGFloat, now: TimeInterval) {
        ground = g
        groundRect = rect
        vel = .zero
        let hard = Pet.isHardLanding(impact: impact)
        set(.land, now: now, for: hard ? 0.35 : 0.16)
        if hard { say(Words.landed, now: now) }
        debugLog("pet \(id): landed on \(g) at \(Int(pos.x)),\(Int(pos.y)) (impact \(Int(impact)))")
    }

    /// Keeps Clawd on whatever he stands on; rides along when a window moves, falls when it's gone.
    private func stickToGround(now: TimeInterval) {
        switch ground {
        case .air:
            return
        case .floor:
            let vf = world.visibleFrame(near: pos)
            if pos.y > vf.minY + 1 { fall(now: now); return }
            pos.y = vf.minY
            pos.x = min(max(pos.x, vf.minX + 9 * unit), vf.maxX - 9 * unit)
        case .window(let id):
            guard world.walkOnWindows, let rect = world.scanner.rects[id] else { fall(now: now); return }
            if let old = groundRect, old != rect {
                world.noteGroundMoved(now: now)      // someone is dragging the window: watch closely
                if old.size == rect.size { pos.x += rect.minX - old.minX }
            }
            groundRect = rect
            pos.y = rect.maxY
            if world.scanner.ledge(of: id, near: pos.x, slack: 3 * unit) == nil { fall(now: now) }
        }
    }

    private func fall(now: TimeInterval) {
        let walking = mood == .walk
        ground = .air
        groundRect = nil
        vel = CGVector(dx: walking ? dir * speed : 0, dy: walking ? 60 : 0)
        set(.fall, now: now, for: .infinity)
        world.scanner.invalidate()
    }

    // MARK: Behaviour

    /// Time for a nap when nobody has done anything for a while – you or Claude.
    static func napDue(userIdle: TimeInterval, sinceClaude: TimeInterval, claudeBusy: Bool) -> Bool {
        !claudeBusy && userIdle > 150 && sinceClaude > 150
    }

    /// Hard enough for a longer squash – and an "Uff!". A happy hop lands at about 560.
    static func isHardLanding(impact: CGFloat) -> Bool { impact > 1100 }

    /// Let go with a swing, not just set down.
    static func isThrow(_ v: CGVector) -> Bool { hypot(v.dx, v.dy) > 900 }

    private func behave(now: TimeInterval, dt: CGFloat) {
        let claudeBusy = world.claudeWorking || world.claudeNeedsYou
        if Pet.napDue(userIdle: world.userIdle, sinceClaude: world.sinceClaude, claudeBusy: claudeBusy),
           !isAsleep, mood != .land {
            awayNap = true                       // nobody's here – time for a nap
            holdSleep = true
            set(.sleep, now: now, for: .infinity)
        } else if awayNap, world.userIdle < 2 || claudeBusy {
            wake(now: now)                       // welcome back – or Claude got going (say, from your phone)
        }
        followClaude(now: now)

        switch mood {
        case .walk:
            walk(dt: dt)
        case .sleep where now >= nextZee:
            addEffect(.zee, now: now)
            nextZee = now + 1.4
        case .ponder:
            showClaudeBubble(world.claudeVerb, spinner: true, now: now)   // follows every new tool
        default:
            break
        }
        if now >= moodUntil { next(now: now) }
    }

    private var wantedClaudeMode: ClaudeMode {
        world.claudeNeedsYou ? .calling : (world.claudeWorking ? .thinking : .off)
    }

    /// Reacts at once when Claude Code starts, needs you or stops – unless Clawd was put to sleep.
    private func followClaude(now: TimeInterval) {
        let wanted = wantedClaudeMode
        guard wanted != claudeMode else { return }
        claudeMode = wanted
        if wanted == .calling { callText = Words.calls.randomElement()! }   // one call per wait, kept while he waves
        if bubble?.until == .infinity { bubble = nil }    // the bubble that belonged to the old state
        if !holdSleep, mood != .land, mood != .wake { next(now: now) }
    }

    private func next(now: TimeInterval) {
        if holdSleep { set(.sleep, now: now, for: .infinity); return }
        if mood == .sleep { wake(now: now); return }
        switch claudeMode {
        case .calling: callForYou(now: now); return
        case .thinking: thinkAlong(now: now); return
        case .off: break
        }
        if mood == .sit, Double.random(in: 0..<1) < 0.3 {
            set(.sleep, now: now, for: .random(in: 9...20))
            return
        }
        let r = Double.random(in: 0..<1)
        if r < 0.44 { startWalk(now: now) }
        else if r < 0.56 { set(.idle, now: now, for: .random(in: 1.5...4)) }
        else if r < 0.67 { set(.look, now: now, for: .random(in: 1.6...2.6)) }
        else if r < 0.79 { set(.sit, now: now, for: .random(in: 4...9)) }
        else if r < 0.90 && world.bubbles && bubble == nil { think(now: now) }
        else if r < 0.95 { hop(now: now, happy: false) }
        else { wave(now: now) }
    }

    private func set(_ m: Mood, now: TimeInterval, for duration: TimeInterval) {
        if m != mood { debugLog("pet \(id): \(mood.rawValue) → \(m.rawValue)") }
        mood = m
        moodUntil = now + duration
        if bubble?.spinner == true && m != .think && m != .ponder { bubble = nil }
        if m == .sleep { nextZee = now + 0.3 }
    }

    // MARK: Claude Code

    private func thinkAlong(now: TimeInterval) {
        set(.ponder, now: now, for: 2)
        showClaudeBubble(world.claudeVerb, spinner: true, now: now)
    }

    /// Waves, with a "!", then stands a moment – until Claude gets its answer.
    private func callForYou(now: TimeInterval) {
        callWave.toggle()
        if callWave {
            set(.wave, now: now, for: 1.4)
            addEffect(.bang, now: now)
        } else {
            set(.idle, now: now, for: 2.2)
        }
        showClaudeBubble(callText, spinner: false, now: now)
    }

    /// Claude's bubbles stay until Claude's state changes, and never cut off "Fertig!" or a greeting.
    private func showClaudeBubble(_ text: String, spinner: Bool, now: TimeInterval) {
        guard world.bubbles else {
            if bubble?.until == .infinity { bubble = nil }
            return
        }
        if let b = bubble, !b.spinner, b.until != .infinity, now < b.until { return }
        if bubble?.text != text || bubble?.spinner != spinner || bubble?.until != .infinity {
            bubble = Bubble(text: text, spinner: spinner, until: .infinity)
        }
    }

    /// Claude Code is done: a happy hop with a heart.
    func celebrate(now: TimeInterval) {
        guard !holdSleep, !dragging else { return }
        claudeMode = wantedClaudeMode                     // so landing doesn't count as a second change
        addEffect(.heart, now: now)
        if world.bubbles { bubble = Bubble(text: Words.done.randomElement()!, spinner: false, until: now + 2.4) }
        if ground != .air { hop(now: now, happy: true) }
    }

    private func startWalk(now: TimeInterval) {
        let range = walkRange()
        let room = 25 * unit
        if pos.x - range.lo < room { dir = 1 }
        else if range.hi - pos.x < room { dir = -1 }
        else if Bool.random() { dir = -dir }
        speed = CGFloat.random(in: 6.5...10) * unit
        walkOffEdge = range.ledge && Double.random(in: 0..<1) < 0.35
        set(.walk, now: now, for: .random(in: 2.5...7))
    }

    private func walk(dt: CGFloat) {
        let step = dir * speed * dt
        pos.x += step
        walkPhase += abs(step) / (1.6 * unit)
        let range = walkRange()
        if range.ledge && walkOffEdge { return }   // keep going and drop off the edge
        if pos.x < range.lo { pos.x = range.lo; dir = 1 }
        else if pos.x > range.hi { pos.x = range.hi; dir = -1 }
    }

    private func walkRange() -> (lo: CGFloat, hi: CGFloat, ledge: Bool) {
        if case .window(let id) = ground, let ledge = world.scanner.ledge(of: id, near: pos.x, slack: 3 * unit) {
            let lo = ledge.minX + 4 * unit, hi = ledge.maxX - 4 * unit
            if lo <= hi { return (lo, hi, true) }
            let mid = (ledge.minX + ledge.maxX) / 2
            return (mid, mid, true)
        }
        let vf = world.visibleFrame(near: pos)
        return (vf.minX + 10 * unit, vf.maxX - 10 * unit, false)
    }

    private func think(now: TimeInterval) {
        let duration = TimeInterval.random(in: 3.5...6)
        set(.think, now: now, for: duration)
        bubble = Bubble(text: Words.verbs.randomElement()! + "…", spinner: true, until: now + duration)
    }

    private func wave(now: TimeInterval) {
        let duration = TimeInterval.random(in: 1.2...1.8)
        set(.wave, now: now, for: duration)
        if world.bubbles, bubble == nil, Bool.random() {
            bubble = Bubble(text: Words.greetings.randomElement()!, spinner: false, until: now + duration)
        }
    }

    private func hop(now: TimeInterval, happy: Bool) {
        ground = .air
        groundRect = nil
        vel = CGVector(dx: happy ? 0 : dir * 45, dy: happy ? 560 : 430)
        set(.hop, now: now, for: .infinity)
        world.scanner.invalidate()
    }

    private func wake(now: TimeInterval) {
        holdSleep = false
        awayNap = false
        addEffect(.bang, now: now)
        say(Words.woken, now: now)
        set(.wake, now: now, for: 0.9)
    }

    // MARK: Commands from the menu

    func sleepNow(now: TimeInterval) {
        holdSleep = true
        if ground != .air { set(.sleep, now: now, for: .infinity) }
    }

    func wakeNow(now: TimeInterval) {
        if isAsleep { wake(now: now) }
    }

    func drop(at point: CGPoint, now: TimeInterval) {
        if dragging { NSCursor.pop() }
        pressed = false
        dragging = false
        holdSleep = false
        awayNap = false
        pos = point
        ground = .air
        groundRect = nil
        vel = CGVector(dx: .random(in: -90...90), dy: 180)
        set(.fall, now: now, for: .infinity)
        world.scanner.invalidate()
    }

    func resize(unit newUnit: CGFloat) {
        unit = newUnit
        view.unit = newUnit
        let size = Art.canvasSize(unit: newUnit)
        panel.setContentSize(size)
        view.frame = NSRect(origin: .zero, size: size)
        panel.setFrameOrigin(panelOrigin())
    }

    func screensChanged(now: TimeInterval) {
        if !world.isOnScreen(pos) { drop(at: world.spawnPoint(unit: unit), now: now) }
    }

    func close() {
        if dragging { NSCursor.pop() }
        panel.orderOut(nil)
        overlay.orderOut(nil)
        panel.close()
        overlay.close()
    }

    // MARK: Mouse

    func mouseDown() {
        let m = NSEvent.mouseLocation
        pressed = true
        pressPoint = m
        grab = CGVector(dx: m.x - pos.x, dy: m.y - pos.y)
        samples = [(CACurrentMediaTime(), m)]
    }

    func mouseDragged() {
        guard pressed else { return }
        let now = CACurrentMediaTime()
        let m = NSEvent.mouseLocation
        if !dragging {
            guard hypot(m.x - pressPoint.x, m.y - pressPoint.y) > 3 else { return }
            dragging = true
            ground = .air
            groundRect = nil
            holdSleep = false
            awayNap = false
            set(.fall, now: now, for: .infinity)
            addEffect(.bang, now: now)
            say(Words.lifted, now: now)
            NSCursor.closedHand.push()
            debugLog("pet \(id): picked up")
        }
        pos = CGPoint(x: m.x - grab.dx, y: m.y - grab.dy)
        record(now, m)
        render(now: now)
    }

    func mouseUp() {
        let now = CACurrentMediaTime()
        let wasDragging = dragging
        let wasPressed = pressed
        pressed = false
        dragging = false
        if wasDragging {
            NSCursor.pop()
            vel = releaseVelocity(now: now)
            if Pet.isThrow(vel) { say(Words.thrown, now: now) }
            world.scanner.invalidate()
            debugLog("pet \(id): let go with velocity \(Int(vel.dx)),\(Int(vel.dy))")
        } else if wasPressed {
            clicked(now: now)
        }
    }

    func showMenu(_ event: NSEvent, in view: NSView) {
        let menu = NSMenu()
        world.fillMenu(menu, for: self)
        NSMenu.popUpContextMenu(menu, with: event, for: view)
    }

    private func clicked(now: TimeInterval) {
        debugLog("pet \(id): clicked")
        if isAsleep { wake(now: now); return }
        addEffect(.heart, now: now)
        say(Words.clicked, now: now)
        if ground != .air { hop(now: now, happy: true) }
    }

    /// A short reaction like "Hihi!" or "Uff!" – if thought bubbles are on.
    private func say(_ texts: [String], now: TimeInterval, for duration: TimeInterval = 2) {
        guard world.bubbles, let text = texts.randomElement() else { return }
        bubble = Bubble(text: text, spinner: false, until: now + duration)
    }

    private func record(_ t: TimeInterval, _ p: CGPoint) {
        samples.append((t, p))
        if samples.count > 16 { samples.removeFirst(samples.count - 16) }
    }

    private func releaseVelocity(now: TimeInterval) -> CGVector {
        let recent = samples.filter { now - $0.t <= 0.08 }
        guard let a = recent.first, let b = recent.last, b.t - a.t > 0.01 else { return .zero }
        let dt = CGFloat(b.t - a.t)
        var v = CGVector(dx: (b.p.x - a.p.x) / dt, dy: (b.p.y - a.p.y) / dt)
        let speed = hypot(v.dx, v.dy)
        if speed < 120 { return .zero }
        if speed > 2600 { v.dx *= 2600 / speed; v.dy *= 2600 / speed }
        return v
    }

    // MARK: Face and drawing

    private func moveEyes(now: TimeInterval) {
        if now >= nextBlink {
            blinkUntil = now + 0.12
            nextBlink = now + (Double.random(in: 0..<1) < 0.15 ? 0.3 : .random(in: 2.2...5.5))
        }
        let m = world.mouse
        let head = CGPoint(x: pos.x, y: pos.y + 6 * unit)
        if !dragging, hypot(m.x - head.x, m.y - head.y) < 260 {
            // The mouse is close: watch it.
            lookX = m.x < head.x - 3 * unit ? -1 : (m.x > head.x + 3 * unit ? 1 : 0)
            lookY = m.y > head.y + 5 * unit ? -1 : (m.y < pos.y ? 1 : 0)
            nextLook = now + 0.8
        } else if now >= nextLook {
            if mood == .look {
                lookX = lookX <= 0 ? 1 : -1
                lookY = 0
                nextLook = now + .random(in: 0.5...0.9)
            } else {
                lookX = [-1, 0, 0, 1].randomElement()!
                lookY = Double.random(in: 0..<1) < 0.15 ? -1 : 0
                nextLook = now + .random(in: 1.2...3.5)
            }
        }
    }

    private func makePose(now: TimeInterval) -> Pose {
        var p = Pose()
        p.lookX = lookX
        p.lookY = lookY
        p.shadow = ground != .air && !dragging

        if dragging {                                  // dangling and kicking
            p.lift = 3
            p.legs = Int(now * 8) % 2 == 0 ? [3, 2, 3, 2] : [2, 3, 2, 3]
            p.leftArmUp = true
            p.rightArmUp = true
            p.eyes = .wide
            p.lookX = 0
            p.lookY = 0
            return p
        }
        if ground == .air {
            p.leftArmUp = true
            p.rightArmUp = true
            if mood == .hop {
                p.legs = [1, 1, 1, 1]
                p.eyes = .happy
            } else {
                p.lift = 3
                p.legs = [3, 3, 3, 3]
                p.eyes = .wide
                p.lookY = vel.dy < 0 ? 1 : -1
            }
            return p
        }
        switch mood {
        case .walk:
            p.legs = [[2, 1, 2, 1], [2, 2, 2, 2], [1, 2, 1, 2], [2, 2, 2, 2]][Int(walkPhase) % 4]
            p.lookX = dir > 0 ? 1 : -1
            p.lookY = 0
        case .sit:
            p.lift = 0
            p.legs = [0, 0, 0, 0]
        case .sleep:
            p.lift = 0
            p.legs = [0, 0, 0, 0]
            p.eyes = .closed
            p.lookX = 0
            p.lookY = 0
        case .land:
            p.lift = 1
            p.legs = [1, 1, 1, 1]
            p.eyes = .closed
        case .think:
            p.lookY = -1
        case .ponder:
            p.lift = 0
            p.legs = [0, 0, 0, 0]
            p.lookY = -1
        case .wave:
            p.eyes = .happy
            let up = Int(now * 5) % 2 == 0
            if dir > 0 { p.rightArmUp = up } else { p.leftArmUp = up }
        case .wake:
            p.eyes = .wide
            p.leftArmUp = true
            p.rightArmUp = true
            p.lookY = -1
        case .hop:
            p.eyes = .happy
            p.leftArmUp = true
            p.rightArmUp = true
        case .idle, .look, .fall:
            break
        }
        if p.eyes == .open && now < blinkUntil { p.eyes = .closed }
        return p
    }

    private func render(now: TimeInterval) {
        let pose = makePose(now: now)
        view.pose = pose
        let origin = panelOrigin()
        if panel.frame.origin != origin { panel.setFrameOrigin(origin) }
        updateMouseCatching(pose: pose)
        updateOverlay(now: now, pose: pose)
    }

    private func panelOrigin() -> CGPoint {
        let scale = panel.backingScaleFactor > 0 ? panel.backingScaleFactor : 2
        let x = pos.x - CGFloat(Art.canvasW) / 2 * unit
        let y = pos.y - CGFloat(Art.canvasH - Art.groundRow) * unit
        return CGPoint(x: (x * scale).rounded() / scale, y: (y * scale).rounded() / scale)
    }

    /// Only catch the mouse while it is over Clawd, so the rest of the screen stays clickable.
    private func updateMouseCatching(pose: Pose) {
        let catching: Bool
        if pressed || dragging {
            catching = true
        } else {
            let m = world.mouse
            let top = pos.y + CGFloat(pose.lift + 9) * unit
            catching = abs(m.x - pos.x) <= 8 * unit && m.y >= pos.y - unit && m.y <= top
        }
        if panel.ignoresMouseEvents == catching { panel.ignoresMouseEvents = !catching }
    }

    private func addEffect(_ kind: Effect.Kind, now: TimeInterval) {
        switch kind {
        case .heart:
            effects.append(Effect(kind: .heart, born: now, life: 1.1, dx: .random(in: -8...8), dy: 4,
                                  drift: .random(in: -14...14), rise: 44))
        case .zee:
            effects.append(Effect(kind: .zee, born: now, life: 2.4, dx: 5 * unit, dy: 4,
                                  drift: 9, rise: 16))
        case .bang:
            effects.append(Effect(kind: .bang, born: now, life: 0.8, dx: 0, dy: 12, drift: 0, rise: 8))
        }
    }

    private func updateOverlay(now: TimeInterval, pose: Pose) {
        effects.removeAll { now - $0.born > $0.life }
        if let b = bubble, now >= b.until { bubble = nil }
        guard bubble != nil || !effects.isEmpty else {
            if overlay.isVisible { overlay.orderOut(nil) }
            return
        }
        let size = Pet.overlaySize
        let head = CGPoint(x: pos.x, y: pos.y + CGFloat(pose.lift + 8) * unit)
        let screen = world.screen(near: pos)
        var origin = CGPoint(x: (head.x - size.width / 2).rounded(), y: (head.y - Pet.overlayBase).rounded())
        origin.x = min(max(origin.x, screen.visible.minX), screen.visible.maxX - size.width)
        origin.y = min(origin.y, screen.frame.maxY - size.height)
        if overlay.frame.origin != origin { overlay.setFrameOrigin(origin) }
        let anchor = CGPoint(x: head.x - origin.x, y: head.y - origin.y)
        // Redraw every frame while something floats; a still bubble only when it changes or moves.
        // Its turning star has a little view of its own.
        let key = effects.isEmpty ? "\(bubble?.text ?? "")|\(bubble?.spinner == true)|\(anchor)" : ""
        if key.isEmpty || key != overlayKey || !overlay.isVisible {
            overlayView.show(bubble: bubble, effects: effects, anchor: anchor, now: now, unit: unit)
        }
        overlayKey = key
        if bubble?.spinner == true { overlayView.turnStar(to: Words.spinnerFrame(at: now)) }
        if !overlay.isVisible { overlay.orderFrontRegardless() }
    }
}

// MARK: - Window title bars as ledges

/// Finds the visible top edges of other apps' windows, so Clawd can stand and walk on them.
/// Only window positions are read (no titles, no contents), which needs no special permission.
@MainActor
final class WindowScanner {
    struct Ledge {
        let windowID: CGWindowID
        let y: CGFloat
        let minX: CGFloat
        let maxX: CGFloat
    }

    private(set) var ledges: [Ledge] = []
    private(set) var rects: [CGWindowID: CGRect] = [:]
    private var lastScan = -TimeInterval.infinity
    private var stale = true
    private let ownPID = ProcessInfo.processInfo.processIdentifier
    private var lastLedgeCount = -1
    private var scanTime: TimeInterval = 0
    private var scanCount = 0
    private var nextTimingLog: TimeInterval = 0

    func invalidate() { stale = true }

    func refresh(now: TimeInterval, every interval: TimeInterval, clearance: CGFloat,
                 screens: [(frame: CGRect, visible: CGRect)]) {
        guard stale || now - lastScan >= interval else { return }
        stale = false
        lastScan = now
        scan(clearance: clearance, screens: screens)
        if debugMode, now >= nextTimingLog, scanCount > 0 {
            debugLog(String(format: "window scans: %d, avg %.2f ms", scanCount, scanTime / Double(scanCount) * 1000))
            nextTimingLog = now + 10
        }
    }

    private func scan(clearance: CGFloat, screens: [(frame: CGRect, visible: CGRect)]) {
        guard let primary = screens.first else { return }
        let started = CACurrentMediaTime()
        let flip = primary.frame.maxY
        let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID)
            as? [[String: Any]] ?? []
        var covering: [CGRect] = []           // windows in front of the one being looked at
        var found: [CGWindowID: CGRect] = [:]
        var result: [Ledge] = []

        for info in list {                    // front to back
            guard let pid = (info[kCGWindowOwnerPID as String] as? NSNumber)?.int32Value, pid != ownPID,
                  let layer = (info[kCGWindowLayer as String] as? NSNumber)?.intValue, (0..<20).contains(layer),
                  let dict = info[kCGWindowBounds as String] as? NSDictionary,
                  let q = CGRect(dictionaryRepresentation: dict as CFDictionary),
                  ((info[kCGWindowAlpha as String] as? NSNumber)?.doubleValue ?? 1) > 0.05
            else { continue }

            let rect = CGRect(x: q.minX, y: flip - q.maxY, width: q.width, height: q.height)
            defer { covering.append(rect) }

            guard layer == 0, rect.width >= 160, rect.height >= 60,
                  let id = (info[kCGWindowNumber as String] as? NSNumber)?.uint32Value else { continue }
            found[id] = rect

            let y = rect.maxY
            guard let screen = screens.first(where: {
                y >= $0.visible.minY + 1 && y + clearance <= $0.visible.maxY &&
                    rect.maxX > $0.visible.minX && rect.minX < $0.visible.maxX
            }) else { continue }

            var parts = [(max(rect.minX, screen.visible.minX), min(rect.maxX, screen.visible.maxX))]
            for c in covering where c.minY < y + clearance * 0.5 && c.maxY > y - 1 {
                parts = parts.flatMap { part -> [(CGFloat, CGFloat)] in
                    if c.maxX <= part.0 || c.minX >= part.1 { return [part] }
                    var rest: [(CGFloat, CGFloat)] = []
                    if c.minX > part.0 { rest.append((part.0, c.minX)) }
                    if c.maxX < part.1 { rest.append((c.maxX, part.1)) }
                    return rest
                }
            }
            for part in parts where part.1 - part.0 >= 48 {
                result.append(Ledge(windowID: id, y: y, minX: part.0, maxX: part.1))
            }
        }
        ledges = result
        rects = found
        scanTime += CACurrentMediaTime() - started
        scanCount += 1
        if result.count != lastLedgeCount {
            lastLedgeCount = result.count
            let desc = result.map { "\(Int($0.minX))–\(Int($0.maxX))@\(Int($0.y))" }.joined(separator: ", ")
            debugLog("ledges: \(result.count) [\(desc)]")
        }
    }

    /// The highest ledge crossed while falling from `y0` to `y1` at `x`.
    func landing(x: CGFloat, from y0: CGFloat, to y1: CGFloat, margin: CGFloat) -> Ledge? {
        ledges.filter { $0.y <= y0 + 0.5 && $0.y >= y1 - 0.5 && x >= $0.minX + margin && x <= $0.maxX - margin }
            .max { $0.y < $1.y }
    }

    func ledge(of id: CGWindowID, near x: CGFloat, slack: CGFloat) -> Ledge? {
        ledges.first { $0.windowID == id && x >= $0.minX - slack && x <= $0.maxX + slack }
    }
}

// MARK: - The app: all Clawds, the menu bar item and the clock

@MainActor
final class World: NSObject, NSApplicationDelegate, NSMenuDelegate {
    private(set) var pets: [Pet] = []
    let scanner = WindowScanner()
    private(set) var mouse = CGPoint.zero
    private(set) var userIdle: TimeInterval = 0
    private(set) var walkOnWindows = Settings.walkOnWindows
    private(set) var bubbles = Settings.thoughtBubbles
    private(set) var unit: CGFloat = [3, 5, 7].contains(Int(Settings.unit)) ? Settings.unit : 5
    private var screens: [(frame: CGRect, visible: CGRect)] = []
    private var statusItem: NSStatusItem?
    private var timer: Timer?
    private var lastTick: TimeInterval = 0
    private var nextIdleCheck: TimeInterval = 0
    private var nextPetID = 1
    private var groundMovedAt = -TimeInterval.infinity
    private let selfTesting = CommandLine.arguments.contains("--selftest")

    func noteGroundMoved(now: TimeInterval) { groundMovedAt = now }

    // MARK: Claude Code

    private(set) var claude = ClaudeWatch()
    private(set) var followClaude = Settings.followClaude
    private var thinkingVerb = Words.verbs.randomElement()! + "…"
    private var nextPrune: TimeInterval = 0

    private var lastClaudeEvent = -TimeInterval.infinity

    var claudeWorking: Bool { followClaude && claude.isWorking }
    var claudeNeedsYou: Bool { followClaude && claude.needsYou }
    /// Seconds since Claude Code last did something (that Clawd pays attention to).
    var sinceClaude: TimeInterval { CACurrentMediaTime() - lastClaudeEvent }

    /// The words in the thought bubble while Claude works.
    var claudeVerb: String {
        if case .tool(let tool)? = claude.activity, let verb = ClaudeWatch.verb(forTool: tool) { return verb }
        return thinkingVerb
    }

    func handleClaude(_ event: ClaudeEvent) {
        let now = CACurrentMediaTime()
        let before = claude.activity
        let finished = claude.apply(event, now: now)
        if followClaude, event.kind != .idle { lastClaudeEvent = now }
        if claude.activity == .thinking && before != .thinking {
            thinkingVerb = Words.verbs.randomElement()! + "…"     // a fresh word for each stretch of thinking
        }
        debugLog("claude: \(event.kind.rawValue)\(event.tool.map { " " + $0 } ?? "") → "
                 + "working \(claude.isWorking), needs you \(claude.needsYou)")
        if finished && followClaude {
            for pet in pets { pet.celebrate(now: now) }
        }
    }

    @objc private func claudeNotification(_ note: Notification) {
        if let event = ClaudeEvent(userInfo: note.userInfo) { handleClaude(event) }
    }

    @objc private func menuToggleClaude() {
        followClaude.toggle()
        Settings.followClaude = followClaude
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        refreshScreens()
        makeStatusItem()
        let count = min(max(Settings.petCount, 1), 12)
        let firstSpot = Self.spawnArgument()
        for i in 0..<count {
            addPet(after: Double(i) * 0.8, at: i == 0 ? firstSpot : nil, remember: false)
        }
        startTimer()

        NotificationCenter.default.addObserver(self, selector: #selector(screensChanged),
                                               name: NSApplication.didChangeScreenParametersNotification, object: nil)
        let workspace = NSWorkspace.shared.notificationCenter
        workspace.addObserver(self, selector: #selector(pause), name: NSWorkspace.screensDidSleepNotification, object: nil)
        workspace.addObserver(self, selector: #selector(resume), name: NSWorkspace.screensDidWakeNotification, object: nil)
        workspace.addObserver(self, selector: #selector(spaceChanged),
                              name: NSWorkspace.activeSpaceDidChangeNotification, object: nil)
        debugLog("Clawd started: \(count) pet(s), unit \(unit), screens \(screens.map { $0.visible })")
        if CommandLine.arguments.contains("--selftest") {
            runSelfTest()                        // without real Claude Code sessions getting in the way
        } else {
            // Clawd is never the active app, so ask for delivery even while "in the background".
            DistributedNotificationCenter.default().addObserver(
                self, selector: #selector(claudeNotification(_:)), name: ClaudeHook.notification,
                object: nil, suspensionBehavior: .deliverImmediately)
        }
    }

    // MARK: Self-test (--selftest): runs every menu command once, then quits

    private static func menuItem(tag: Int, object: Any? = nil) -> NSMenuItem {
        let item = NSMenuItem()
        item.tag = tag
        item.representedObject = object
        return item
    }

    private func runSelfTest() {
        typealias Step = (name: String, action: @MainActor () -> Void, expect: (@MainActor () -> Bool)?)
        func claude(_ kind: ClaudeEvent.Kind, _ tool: String? = nil) -> @MainActor () -> Void {
            { self.handleClaude(ClaudeEvent(kind: kind, session: "selftest", tool: tool)) }
        }
        let first = { self.pets.first }
        var heard: [String?] = []                     // what the pets said right after a step's action
        let steps: [Step] = [
            ("add pet", { self.menuAddPet() }, nil),
            ("size small", { self.menuSetSize(World.menuItem(tag: 3)) }, nil),
            ("size large", { self.menuSetSize(World.menuItem(tag: 7)) }, nil),
            ("size medium", { self.menuSetSize(World.menuItem(tag: 5)) }, nil),
            ("toggle sleep", { self.menuToggleSleep() }, nil),
            ("wake all", { self.menuToggleSleep(); heard = self.pets.map { $0.bubbleText } },
             { !heard.isEmpty && heard.allSatisfy { Words.woken.contains($0 ?? "") } }),
            ("click", { first()?.mouseDown(); first()?.mouseUp(); heard = [first()?.bubbleText] },
             { Words.clicked.contains((heard.first ?? nil) ?? "") }),
            ("call all", { self.menuCallAll() }, nil),
            ("toggle windows", { self.menuToggleWindows() }, nil),
            ("toggle windows", { self.menuToggleWindows() }, nil),
            ("toggle bubbles", { self.menuToggleBubbles() }, nil),
            ("toggle bubbles", { self.menuToggleBubbles() }, nil),
            ("claude prompt", claude(.prompt),
             { first()?.mood == .ponder && first()?.bubbleText?.hasSuffix("…") == true }),
            ("claude reads", claude(.toolStart, "Read"), { first()?.mood == .ponder && first()?.bubbleText == "Liest…" }),
            ("pondering is cheap", { OverlayView.draws = 0; StarView.draws = 0 }, {  // the star turns, the bubble stays
                debugLog("selftest: \(OverlayView.draws) bubble redraws, \(StarView.draws) star turns in 1.5 s")
                return OverlayView.draws <= 8 && StarView.draws >= 10
            }),
            ("claude asks", claude(.toolStart, "AskUserQuestion"),
             { [.wave, .idle].contains(first()?.mood) && Words.calls.contains(first()?.bubbleText ?? "") }),
            ("claude answered", claude(.toolEnd, "AskUserQuestion"), { first()?.mood == .ponder }),
            ("bubbles off", { self.menuToggleBubbles() }, { first()?.mood == .ponder && first()?.bubbleText == nil }),
            ("quiet click", { first()?.mouseDown(); first()?.mouseUp(); heard = [first()?.bubbleText] },
             { heard.count == 1 && heard[0] == nil }),             // bubbles off: he keeps it to himself
            ("bubbles on", { self.menuToggleBubbles() }, { first()?.bubbleText?.hasSuffix("…") == true }),
            ("claude done", claude(.stop),
             { Words.done.contains(first()?.bubbleText ?? "") && !self.claude.isWorking }),
            ("sleep, then prompt", { self.menuToggleSleep(); claude(.prompt)() },
             { first()?.mood == .sleep && first()?.bubbleText == nil }),
            ("wake, then done", { self.menuToggleSleep(); claude(.stop)() }, { first()?.isAsleep == false }),
            ("claude off, prompt", { self.menuToggleClaude(); claude(.prompt)() },
             { first()?.mood != .ponder && !self.claudeWorking }),
            ("claude on", { self.menuToggleClaude() }, { first()?.mood == .ponder && self.claudeWorking }),
            ("claude done", claude(.stop), { !self.claudeWorking }),
            ("nobody here: nap", { self.userIdle = 999; self.lastClaudeEvent = -.infinity },
             { self.pets.allSatisfy { $0.isAsleep } }),
            ("claude starts while you're away", claude(.prompt),   // e.g. from your phone: wake up and think along
             { self.pets.allSatisfy { !$0.isAsleep } && first()?.mood == .ponder }),
            ("back, claude done", { self.userIdle = 0; claude(.stop)() }, { !self.claudeWorking }),
            ("build menus", {
                let status = NSMenu()
                self.menuNeedsUpdate(status)
                let context = NSMenu()
                self.fillMenu(context, for: self.pets.first)
                let titles = { (m: NSMenu) in m.items.map { $0.isSeparatorItem ? "—" : $0.title }.joined(separator: " | ") }
                debugLog("status menu: \(titles(status))")
                debugLog("pet menu: \(titles(context))")
            }, nil),
            ("remove pet", { self.menuRemovePet(World.menuItem(tag: 0, object: self.pets.last)) }, nil),
        ]
        Task { @MainActor in
            var failures = 0
            try? await Task.sleep(nanoseconds: 1_500_000_000)
            for step in steps {
                step.action()
                try? await Task.sleep(nanoseconds: 1_500_000_000)
                let ok = step.expect?() ?? true
                if !ok { failures += 1 }
                let looks = self.pets.map { "\($0.mood.rawValue)/\($0.bubbleText ?? "-")" }.joined(separator: " ")
                debugLog("selftest \(ok ? "" : "✗ ")\(step.name): pets \(self.pets.count) [\(looks)], "
                         + "asleep \(self.pets.filter { $0.isAsleep }.count), unit \(self.unit), "
                         + "windows \(self.walkOnWindows), bubbles \(self.bubbles), claude \(self.followClaude) "
                         + "working \(self.claude.isWorking) needs \(self.claude.needsYou), saved count \(Settings.petCount)")
            }
            debugLog(failures == 0 ? "selftest done" : "selftest done: \(failures) ✗")
            exit(failures == 0 ? 0 : 1)
        }
    }

    private static func spawnArgument() -> CGPoint? {
        let args = CommandLine.arguments
        guard let i = args.firstIndex(of: "--spawn-at"), i + 1 < args.count else { return nil }
        let parts = args[i + 1].split(separator: ",").compactMap { Double($0) }
        return parts.count == 2 ? CGPoint(x: parts[0], y: parts[1]) : nil
    }

    // MARK: Clock

    private func startTimer(fps: Double = 60) {
        guard timer == nil else { return }
        lastTick = CACurrentMediaTime()
        let t = Timer(timeInterval: 1.0 / fps, target: self, selector: #selector(tick), userInfo: nil, repeats: true)
        t.tolerance = 0.2 / fps
        RunLoop.main.add(t, forMode: .common)
        timer = t
    }

    /// Runs the clock only as fast as the busiest Clawd needs.
    private func adjustFrameRate() {
        let fps = pets.map(\.desiredFPS).max() ?? 20
        guard let timer, abs(timer.timeInterval - 1.0 / fps) > 0.0001 else { return }
        timer.invalidate()
        self.timer = nil
        startTimer(fps: fps)
        debugLog("clock → \(Int(fps)) fps")
    }

    @objc private func tick() {
        let now = CACurrentMediaTime()
        let dt = CGFloat(min(max(now - lastTick, 0), 1.0 / 20.0))
        lastTick = now
        mouse = NSEvent.mouseLocation
        if now >= nextIdleCheck, !selfTesting {         // the self-test must not depend on your coffee break
            userIdle = CGEventSource.secondsSinceLastEventType(.combinedSessionState,
                                                               eventType: CGEventType(rawValue: ~0)!)
            nextIdleCheck = now + 1
        }
        if now >= nextPrune {
            nextPrune = now + 5
            if claude.prune(now: now) { debugLog("claude: forgot a session that went quiet") }
        }
        if walkOnWindows {
            // Only look at other windows while it matters, and quickly only while one is moving.
            let riding = pets.contains { $0.isOnWindow }
            let flying = pets.contains { $0.isAirborne }
            if riding || flying {
                let interval: TimeInterval
                if riding && now - groundMovedAt < 1.5 { interval = 1.0 / 15.0 }
                else if flying { interval = 1.0 / 8.0 }
                else { interval = 1.0 / 4.0 }
                scanner.refresh(now: now, every: interval, clearance: 12 * unit, screens: screens)
            }
        }
        for pet in pets { pet.tick(now: now, dt: dt) }
        adjustFrameRate()
    }

    @objc private func pause() {
        timer?.invalidate()
        timer = nil
        debugLog("paused (displays asleep)")
    }

    @objc private func resume() {
        startTimer()
        debugLog("resumed")
    }

    @objc private func spaceChanged() { scanner.invalidate() }

    // MARK: Screens

    @objc private func screensChanged() {
        refreshScreens()
        let now = CACurrentMediaTime()
        for pet in pets { pet.screensChanged(now: now) }
    }

    private func refreshScreens() {
        screens = NSScreen.screens.map { ($0.frame, $0.visibleFrame) }
        scanner.invalidate()
    }

    func screen(near p: CGPoint) -> (frame: CGRect, visible: CGRect) {
        if let s = screens.first(where: { $0.frame.contains(p) }) { return s }
        var best = screens.first ?? (CGRect(x: 0, y: 0, width: 1440, height: 900),
                                     CGRect(x: 0, y: 0, width: 1440, height: 875))
        var bestDistance = CGFloat.infinity
        for s in screens {
            let dx = max(s.frame.minX - p.x, 0, p.x - s.frame.maxX)
            let dy = max(s.frame.minY - p.y, 0, p.y - s.frame.maxY)
            if dx * dx + dy * dy < bestDistance { bestDistance = dx * dx + dy * dy; best = s }
        }
        return best
    }

    func visibleFrame(near p: CGPoint) -> CGRect { screen(near: p).visible }

    func isOnScreen(_ p: CGPoint) -> Bool {
        screens.contains { $0.frame.insetBy(dx: -2, dy: -2).contains(p) }
    }

    func spawnPoint(unit u: CGFloat) -> CGPoint {
        let vf = screens.first?.visible ?? CGRect(x: 0, y: 0, width: 1440, height: 875)
        let lo = vf.minX + 14 * u, hi = max(lo, vf.maxX - 14 * u)
        return CGPoint(x: .random(in: lo...hi), y: vf.maxY - 4 * u)
    }

    // MARK: Clawds

    func addPet(after delay: TimeInterval = 0, at point: CGPoint? = nil, remember: Bool = true) {
        Task { @MainActor [weak self] in
            if delay > 0 { try? await Task.sleep(nanoseconds: UInt64(delay * 1_000_000_000)) }
            guard let self else { return }
            let start = point ?? self.spawnPoint(unit: self.unit)
            let pet = Pet(id: self.nextPetID, world: self, unit: self.unit, at: start)
            self.nextPetID += 1
            self.pets.append(pet)
            if remember { Settings.petCount = self.pets.count }
            debugLog("pet \(pet.id): dropped in at \(Int(start.x)),\(Int(start.y))")
        }
    }

    // MARK: Menu

    private func makeStatusItem() {
        let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
        item.button?.image = Icons.statusBarImage()
        item.button?.toolTip = "Clawd"
        let menu = NSMenu()
        menu.delegate = self
        item.menu = menu
        statusItem = item
        if debugMode {
            Task { @MainActor [weak item] in
                try? await Task.sleep(nanoseconds: 1_000_000_000)
                guard let item, let window = item.button?.window else { return }
                debugLog("menu bar icon: visible \(item.isVisible), frame \(window.frame), "
                         + "on screen \(window.occlusionState.contains(.visible))")
            }
        }
    }

    func menuNeedsUpdate(_ menu: NSMenu) {
        menu.removeAllItems()
        fillMenu(menu, for: nil)
    }

    func fillMenu(_ menu: NSMenu, for pet: Pet?) {
        @discardableResult
        func add(_ title: String, _ action: Selector, key: String = "", on: Bool? = nil,
                 object: Any? = nil) -> NSMenuItem {
            let item = NSMenuItem(title: title, action: action, keyEquivalent: key)
            item.target = self
            item.representedObject = object
            if let on { item.state = on ? .on : .off }
            menu.addItem(item)
            return item
        }

        add("Neuer Clawd", #selector(menuAddPet), key: "n")
        if pets.count > 1 {
            add(pet == nil ? "Einen Clawd wegschicken" : "Diesen Clawd wegschicken",
                #selector(menuRemovePet(_:)), object: pet)
        }
        menu.addItem(.separator())
        let allAsleep = !pets.isEmpty && pets.allSatisfy { $0.isAsleep }
        add(allAsleep ? (pets.count > 1 ? "Alle aufwecken" : "Aufwecken")
                      : (pets.count > 1 ? "Alle schlafen legen" : "Schlafen legen"),
            #selector(menuToggleSleep))
        add(pets.count > 1 ? "Alle zu mir rufen" : "Zu mir rufen", #selector(menuCallAll))
        menu.addItem(.separator())
        add("Auf Fenstern laufen", #selector(menuToggleWindows), on: walkOnWindows)
        add("Gedankenblasen", #selector(menuToggleBubbles), on: bubbles)
        add("Bei Claude Code mitdenken", #selector(menuToggleClaude), on: followClaude)
        let sizes = NSMenu()
        for (title, u) in [("Klein", 3), ("Mittel", 5), ("Groß", 7)] {
            let item = NSMenuItem(title: title, action: #selector(menuSetSize(_:)), keyEquivalent: "")
            item.target = self
            item.tag = u
            item.state = Int(unit) == u ? .on : .off
            sizes.addItem(item)
        }
        let sizeItem = NSMenuItem(title: "Größe", action: nil, keyEquivalent: "")
        sizeItem.submenu = sizes
        menu.addItem(sizeItem)
        add("Beim Anmelden starten", #selector(menuToggleLoginItem), on: LoginItem.isEnabled)
        menu.addItem(.separator())
        add("Clawd beenden", #selector(menuQuit), key: "q")
    }

    @objc private func menuToggleLoginItem() {
        let wanted = !LoginItem.isEnabled
        do {
            try LoginItem.set(wanted)
            debugLog("login item: \(LoginItem.statusText)")
        } catch {
            if #available(macOS 14, *) { NSApp.activate() } else { NSApp.activate(ignoringOtherApps: true) }
            let alert = NSAlert()
            alert.messageText = wanted ? "Autostart ließ sich nicht einschalten"
                                       : "Autostart ließ sich nicht ausschalten"
            alert.informativeText = "\(error.localizedDescription)\n\nDu kannst Clawd auch selbst unter "
                + "Systemeinstellungen → Allgemein → Anmeldeobjekte eintragen oder entfernen."
            alert.runModal()
        }
    }

    @objc private func menuAddPet() {
        addPet()
    }

    @objc private func menuRemovePet(_ sender: NSMenuItem) {
        guard pets.count > 1, let pet = (sender.representedObject as? Pet) ?? pets.last else { return }
        pet.close()
        pets.removeAll { $0 === pet }
        Settings.petCount = pets.count
    }

    @objc private func menuToggleSleep() {
        let now = CACurrentMediaTime()
        let allAsleep = pets.allSatisfy { $0.isAsleep }
        for pet in pets {
            if allAsleep { pet.wakeNow(now: now) } else { pet.sleepNow(now: now) }
        }
    }

    @objc private func menuCallAll() {
        let now = CACurrentMediaTime()
        let spread = CGFloat(pets.count - 1) * 14
        for (i, pet) in pets.enumerated() {
            pet.drop(at: CGPoint(x: mouse.x + CGFloat(i) * 28 - spread, y: mouse.y), now: now)
        }
    }

    @objc private func menuToggleWindows() {
        walkOnWindows.toggle()
        Settings.walkOnWindows = walkOnWindows
        scanner.invalidate()
    }

    @objc private func menuToggleBubbles() {
        bubbles.toggle()
        Settings.thoughtBubbles = bubbles
    }

    @objc private func menuSetSize(_ sender: NSMenuItem) {
        unit = CGFloat(sender.tag)
        Settings.unit = unit
        for pet in pets { pet.resize(unit: unit) }
    }

    @objc private func menuQuit() {
        NSApp.terminate(nil)
    }
}

// MARK: - Icons and the pose sheet

enum Icons {
    /// Clawd in orange for the menu bar, eyes cut out.
    static func statusBarImage() -> NSImage {
        let image = NSImage(size: NSSize(width: 18, height: 12), flipped: true) { _ in
            var pose = Pose()
            pose.shadow = false
            Art.draw(pose, unit: 1, at: CGPoint(x: -1, y: -1), punchEyes: true)
            return true
        }
        image.isTemplate = false
        return image
    }

    static func writeIconset(to dir: URL) throws {
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let sizes: [(String, Int)] = [
            ("16x16", 16), ("16x16@2x", 32), ("32x32", 32), ("32x32@2x", 64),
            ("128x128", 128), ("128x128@2x", 256), ("256x256", 256), ("256x256@2x", 512),
            ("512x512", 512), ("512x512@2x", 1024),
        ]
        for (name, pixels) in sizes {
            try png(appIcon(pixels: pixels)).write(to: dir.appendingPathComponent("icon_\(name).png"))
        }
    }

    /// Every pose plus a few scenes with bubbles and effects – handy to check the art.
    static func writeSheet(to url: URL) throws {
        func pose(_ edit: (inout Pose) -> Void) -> Pose { var p = Pose(); edit(&p); return p }
        func flying(_ p: inout Pose) { p.leftArmUp = true; p.rightArmUp = true; p.shadow = false }
        let poses: [(String, Pose)] = [
            ("stehen", Pose()),
            ("laufen 1", pose { $0.legs = [2, 1, 2, 1]; $0.lookX = 1 }),
            ("laufen 2", pose { $0.lookX = 1 }),
            ("laufen 3", pose { $0.legs = [1, 2, 1, 2]; $0.lookX = 1 }),
            ("blinzeln", pose { $0.eyes = .closed }),
            ("schaut links", pose { $0.lookX = -1 }),
            ("schaut hoch", pose { $0.lookY = -1 }),
            ("sitzen", pose { $0.lift = 0; $0.legs = [0, 0, 0, 0] }),
            ("schlafen", pose { $0.lift = 0; $0.legs = [0, 0, 0, 0]; $0.eyes = .closed }),
            ("landen", pose { $0.lift = 1; $0.legs = [1, 1, 1, 1]; $0.eyes = .closed }),
            ("hüpfen", pose { flying(&$0); $0.legs = [1, 1, 1, 1]; $0.eyes = .happy }),
            ("fallen", pose { flying(&$0); $0.lift = 3; $0.legs = [3, 3, 3, 3]; $0.eyes = .wide }),
            ("getragen", pose { flying(&$0); $0.lift = 3; $0.legs = [3, 2, 3, 2]; $0.eyes = .wide }),
            ("winken", pose { $0.rightArmUp = true; $0.eyes = .happy }),
            ("aufwachen", pose { $0.leftArmUp = true; $0.rightArmUp = true; $0.eyes = .wide; $0.lookY = -1 }),
            ("denkt mit", pose { $0.lift = 0; $0.legs = [0, 0, 0, 0]; $0.lookY = -1 }),
        ]
        let pondering = pose { $0.lift = 0; $0.legs = [0, 0, 0, 0]; $0.lookY = -1 }
        let now: TimeInterval = 100.5                       // spinner shows "✻"
        let scenes: [(String, Pose, Bubble?, [Effect])] = [
            ("denkt nach", pose { $0.lookY = -1 },
             Bubble(text: "Pondering…", spinner: true, until: .infinity), []),
            ("grüßt", pose { $0.rightArmUp = true; $0.eyes = .happy },
             Bubble(text: "Moin!", spinner: false, until: .infinity), []),
            ("schläft", pose { $0.lift = 0; $0.legs = [0, 0, 0, 0]; $0.eyes = .closed }, nil, [
                Effect(kind: .zee, born: now - 0.5, life: 2.4, dx: 25, dy: 4, drift: 9, rise: 16),
                Effect(kind: .zee, born: now - 1.9, life: 2.4, dx: 25, dy: 4, drift: 9, rise: 16),
            ]),
            ("angeklickt", pose { flying(&$0); $0.legs = [1, 1, 1, 1]; $0.eyes = .happy }, nil, [
                Effect(kind: .heart, born: now - 0.35, life: 1.1, dx: 2, dy: 4, drift: 6, rise: 44),
            ]),
            ("hochgehoben", pose { flying(&$0); $0.lift = 3; $0.legs = [3, 2, 3, 2]; $0.eyes = .wide }, nil, [
                Effect(kind: .bang, born: now - 0.3, life: 0.8, dx: 0, dy: 12, drift: 0, rise: 8),
            ]),
            ("Claude liest", pondering, Bubble(text: "Liest…", spinner: true, until: .infinity), []),
            ("Claude im Terminal", pondering, Bubble(text: "Führt Befehl aus…", spinner: true, until: .infinity), []),
            ("Claude braucht dich", pose { $0.rightArmUp = true; $0.eyes = .happy },
             Bubble(text: "Claude braucht dich!", spinner: false, until: .infinity), [
                Effect(kind: .bang, born: now - 0.3, life: 0.8, dx: 0, dy: 12, drift: 0, rise: 8),
             ]),
            ("Claude ist fertig", pose { flying(&$0); $0.legs = [1, 1, 1, 1]; $0.eyes = .happy },
             Bubble(text: "Fertig!", spinner: false, until: .infinity), [
                Effect(kind: .heart, born: now - 0.35, life: 1.1, dx: 2, dy: 4, drift: 6, rise: 44),
             ]),
        ]

        let poseUnit: CGFloat = 6, sceneUnit: CGFloat = 5
        let poseCanvas = Art.canvasSize(unit: poseUnit)
        let cols = 5
        let cellW = poseCanvas.width + 24, cellH = poseCanvas.height + 34
        let poseRows = (poses.count + cols - 1) / cols
        let width = cellW * CGFloat(cols)
        let sceneCols = 3                                    // wide enough for the longest bubble
        let sceneW = width / CGFloat(sceneCols), sceneH: CGFloat = 175
        let sceneRows = (scenes.count + sceneCols - 1) / sceneCols
        let height = cellH * CGFloat(poseRows) + sceneH * CGFloat(sceneRows) + 10
        let labelAttrs: [NSAttributedString.Key: Any] = [
            .font: NSFont.systemFont(ofSize: 12, weight: .medium),
            .foregroundColor: NSColor(white: 0.85, alpha: 1),
        ]

        let rep = bitmap(width: width, height: height, scale: 2) {
            NSColor(srgbRed: 0.15, green: 0.15, blue: 0.16, alpha: 1).setFill()
            NSRect(x: 0, y: 0, width: width, height: height).fill()
            for (i, entry) in poses.enumerated() {
                let x = CGFloat(i % cols) * cellW + 12
                let y = height - CGFloat(i / cols + 1) * cellH + 24
                NSColor(white: 1, alpha: 0.05).setFill()
                NSRect(origin: CGPoint(x: x, y: y), size: poseCanvas).fill()
                drawPose(entry.1, unit: poseUnit, origin: CGPoint(x: x, y: y))
                NSAttributedString(string: entry.0, attributes: labelAttrs).draw(at: NSPoint(x: x, y: y - 18))
            }
            let canvas = Art.canvasSize(unit: sceneUnit)
            for (i, scene) in scenes.enumerated() {
                let row = i / sceneCols, col = i % sceneCols
                let cell = NSRect(x: CGFloat(col) * sceneW, y: 10 + CGFloat(sceneRows - 1 - row) * sceneH,
                                  width: sceneW, height: sceneH)
                NSColor(white: 1, alpha: (row + col) % 2 == 0 ? 0.04 : 0.07).setFill()
                cell.fill()
                let origin = CGPoint(x: cell.midX - canvas.width / 2, y: cell.minY + 22)
                drawPose(scene.1, unit: sceneUnit, origin: origin)
                let top = Art.groundRow - scene.1.lift - 8
                let anchor = CGPoint(x: cell.midX, y: origin.y + CGFloat(Art.canvasH - top) * sceneUnit)
                let box = scene.2.map {
                    OverlayArt.bubble($0, anchor: anchor, bounds: cell, star: Words.spinnerFrame(at: now), dark: true)
                }
                for effect in scene.3 {
                    OverlayArt.effect(effect, anchor: OverlayArt.effectAnchor(anchor, above: box),
                                      now: now, unit: sceneUnit)
                }
                NSAttributedString(string: scene.0, attributes: labelAttrs)
                    .draw(at: NSPoint(x: cell.minX + 10, y: cell.minY + 4))
            }
        }
        try png(rep).write(to: url)
    }

    // MARK: Helpers

    private static func appIcon(pixels: Int) -> NSBitmapImageRep {
        let s = CGFloat(pixels)
        return bitmap(width: s, height: s, scale: 1) {
            let inset = s * 100 / 1024
            let rect = NSRect(x: inset, y: inset, width: s - 2 * inset, height: s - 2 * inset)
            let path = NSBezierPath(roundedRect: rect, xRadius: rect.width * 0.225, yRadius: rect.width * 0.225)
            NSGradient(starting: NSColor(srgbRed: 0.21, green: 0.19, blue: 0.17, alpha: 1),
                       ending: NSColor(srgbRed: 0.09, green: 0.08, blue: 0.075, alpha: 1))?
                .draw(in: path, angle: -90)
            let raw = rect.width * 0.62 / 18
            let u = raw >= 4 ? floor(raw) : raw
            var pose = Pose()
            pose.shadow = false
            drawPose(pose, unit: u, origin: CGPoint(x: rect.midX - 10 * u, y: rect.midY - 6 * u))
        }
    }

    /// Draws a pose with its canvas' bottom-left corner at `origin` (in an unflipped context).
    private static func drawPose(_ pose: Pose, unit u: CGFloat, origin: CGPoint) {
        let size = Art.canvasSize(unit: u)
        let image = NSImage(size: size, flipped: true) { _ in
            Art.draw(pose, unit: u)
            return true
        }
        image.draw(in: NSRect(origin: origin, size: size))
    }

    private static func bitmap(width: CGFloat, height: CGFloat, scale: CGFloat,
                               draw: () -> Void) -> NSBitmapImageRep {
        let rep = NSBitmapImageRep(bitmapDataPlanes: nil,
                                   pixelsWide: Int((width * scale).rounded()),
                                   pixelsHigh: Int((height * scale).rounded()),
                                   bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
                                   colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
        rep.size = NSSize(width: width, height: height)
        NSGraphicsContext.saveGraphicsState()
        NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
        draw()
        NSGraphicsContext.restoreGraphicsState()
        return rep
    }

    private static func png(_ rep: NSBitmapImageRep) throws -> Data {
        guard let data = rep.representation(using: .png, properties: [:]) else {
            throw CocoaError(.fileWriteUnknown)
        }
        return data
    }
}

// MARK: - Unit tests (--unittest)

@MainActor
enum UnitTests {
    private typealias Check = (Bool, String) -> Void

    /// Runs every check, prints the failures and returns how many failed.
    static func run() -> Int {
        var passed = 0, failed = 0
        func check(_ ok: Bool, _ name: String) {
            if ok { passed += 1 } else { failed += 1; print("✗ \(name)") }
        }
        claudeEvents(check)
        claudeWatch(check)
        claudeVerbs(check)
        claudeHooks(check)
        overlayLayout(check)
        naps(check)
        texts(check)
        reactions(check)
        print(failed == 0 ? "✓ \(passed) Prüfungen bestanden"
                          : "✗ \(failed) von \(passed + failed) Prüfungen fehlgeschlagen")
        return failed
    }

    private static func claudeEvents(_ check: Check) {
        func event(_ json: [String: Any]) -> ClaudeEvent? { ClaudeEvent(hookInput: json) }
        let prompt = event(["hook_event_name": "UserPromptSubmit", "session_id": "s1", "prompt": "geheim"])
        check(prompt == ClaudeEvent(kind: .prompt, session: "s1"), "UserPromptSubmit → prompt, Sitzung s1")
        check(!"\(String(describing: prompt)) \(prompt?.userInfo ?? [:])".contains("geheim"),
              "der Text der Nachricht wird nicht übernommen")
        check(event(["hook_event_name": "PreToolUse", "session_id": "s1", "tool_name": "Read",
                     "tool_input": ["file_path": "/etc/hosts"]])
              == ClaudeEvent(kind: .toolStart, session: "s1", tool: "Read"), "PreToolUse → toolStart Read")
        for name in ["PostToolUse", "PostToolUseFailure"] {
            check(event(["hook_event_name": name, "session_id": "s1", "tool_name": "Bash"])
                  == ClaudeEvent(kind: .toolEnd, session: "s1", tool: "Bash"), "\(name) → toolEnd Bash")
        }
        func note(_ extra: [String: Any]) -> ClaudeEvent.Kind? {
            event(["hook_event_name": "Notification", "session_id": "s1"].merging(extra) { $1 })?.kind
        }
        check(note(["notification_type": "permission_prompt"]) == .needsYou, "permission_prompt → needsYou")
        check(note(["notification_type": "elicitation_dialog"]) == .needsYou, "elicitation_dialog → needsYou")
        check(note(["notification_type": "idle_prompt"]) == .idle, "idle_prompt → idle")
        check(note(["message": "Claude needs your permission to use Bash"]) == .needsYou,
              "Notification ohne Typ, Erlaubnis → needsYou")
        check(note(["message": "Claude is waiting for your input"]) == .idle, "Notification ohne Typ, wartet → idle")
        check(event(["hook_event_name": "Stop", "session_id": "s1"])?.kind == .stop, "Stop → stop")
        check(event(["hook_event_name": "SessionEnd", "session_id": "s1"])?.kind == .sessionEnd,
              "SessionEnd → sessionEnd")
        check(event(["hook_event_name": "SubagentStop", "session_id": "s1"]) == nil, "SubagentStop wird ignoriert")
        let read = ClaudeEvent(kind: .toolStart, session: "s1", tool: "Read")
        check(ClaudeEvent(userInfo: read.userInfo) == read, "userInfo hin und zurück")
    }

    private static func claudeWatch(_ check: Check) {
        func ev(_ kind: ClaudeEvent.Kind, _ session: String = "a", _ tool: String? = nil) -> ClaudeEvent {
            ClaudeEvent(kind: kind, session: session, tool: tool)
        }
        var w = ClaudeWatch()
        w.apply(ev(.prompt), now: 0)
        check(w.isWorking && !w.needsYou && w.activity == .thinking, "nach dem Prompt: denkt")
        w.apply(ev(.toolStart, "a", "Read"), now: 1)
        check(w.activity == .tool("Read"), "Read läuft")
        w.apply(ev(.toolStart, "a", "AskUserQuestion"), now: 2)
        check(w.needsYou && !w.isWorking, "Rückfrage: braucht dich")
        w.apply(ev(.toolEnd, "a", "AskUserQuestion"), now: 3)
        check(w.isWorking && !w.needsYou, "Rückfrage beantwortet: arbeitet wieder")
        w.apply(ev(.needsYou), now: 4)
        check(w.needsYou && !w.isWorking, "Erlaubnis gefragt: braucht dich")
        w.apply(ev(.toolEnd, "a", "Bash"), now: 5)
        check(w.activity == .thinking && !w.needsYou, "Erlaubnis erteilt: denkt weiter")
        check(w.apply(ev(.stop), now: 6) && w.sessions.isEmpty && !w.isWorking, "Stop: fertig, nichts mehr offen")

        var two = ClaudeWatch()
        two.apply(ev(.prompt, "a"), now: 0)
        two.apply(ev(.prompt, "b"), now: 0)
        check(two.apply(ev(.stop, "a"), now: 1) && two.isWorking, "zwei Sitzungen: eine fertig, die andere arbeitet")

        var odd = ClaudeWatch()
        odd.apply(ev(.idle, "x"), now: 0)
        check(odd.sessions.isEmpty, "idle legt keine Sitzung an")
        odd.apply(ev(.toolStart, "y", "Grep"), now: 0)
        check(odd.isWorking, "Werkzeug ohne vorherigen Prompt: arbeitet")
        check(!odd.apply(ev(.sessionEnd, "y"), now: 1) && odd.sessions.isEmpty, "SessionEnd: weg, ohne Freudensprung")

        var latest = ClaudeWatch()
        latest.apply(ev(.toolStart, "a", "Read"), now: 1)
        latest.apply(ev(.toolStart, "b", "Bash"), now: 2)
        check(latest.activity == .tool("Bash"), "das neueste Ereignis bestimmt die Anzeige")

        var quiet = ClaudeWatch()
        quiet.apply(ev(.prompt), now: 0)
        quiet.prune(now: 599)
        check(quiet.isWorking, "599 s still beim Denken: bleibt")
        quiet.prune(now: 601)
        check(!quiet.isWorking, "601 s still beim Denken: vergessen (Esc)")
        var long = ClaudeWatch()
        long.apply(ev(.toolStart, "a", "Bash"), now: 0)
        long.prune(now: 1000)
        check(long.isWorking, "Befehl läuft seit 1000 s: bleibt")
        long.prune(now: 1801)
        check(!long.isWorking, "Befehl seit 1801 s still: vergessen")
    }

    private static func claudeVerbs(_ check: Check) {
        let expected: [(String, String?)] = [
            ("Read", "Liest…"), ("NotebookRead", "Liest…"),
            ("Edit", "Schreibt…"), ("MultiEdit", "Schreibt…"), ("Write", "Schreibt…"), ("NotebookEdit", "Schreibt…"),
            ("Bash", "Führt Befehl aus…"),
            ("Glob", "Sucht…"), ("Grep", "Sucht…"),
            ("WebFetch", "Surft…"), ("WebSearch", "Surft…"),
            ("TodoWrite", "Plant…"), ("Task", "Plant…"), ("Agent", "Plant…"),
            ("mcp__x__y", nil),
        ]
        for (tool, verb) in expected {
            check(ClaudeWatch.verb(forTool: tool) == verb, "Wort für \(tool)")
        }
    }

    private static func claudeHooks(_ check: Check) {
        let exe = "/Applications/Clawd.app/Contents/MacOS/Clawd"
        let foreign: [String: Any] = ["type": "command", "timeout": 5, "command": "other-tool prompt"]
        let original: [String: Any] = [
            "theme": "dark",
            "hooks": [
                "UserPromptSubmit": [["hooks": [foreign]]],
                "Stop": [["hooks": [["type": "command", "timeout": 5, "command": "other-tool stop"]]]],
            ],
        ]
        let events = ["UserPromptSubmit", "PreToolUse", "PostToolUse", "PostToolUseFailure",
                      "Notification", "Stop", "SessionEnd"]
        func groups(_ root: [String: Any], _ event: String) -> [[String: Any]] {
            (root["hooks"] as? [String: Any])?[event] as? [[String: Any]] ?? []
        }
        func clawdCount(_ root: [String: Any], _ event: String) -> Int {
            groups(root, event).flatMap { $0["hooks"] as? [[String: Any]] ?? [] }
                .filter { ($0["command"] as? String ?? "").contains(ClaudeHook.marker) }.count
        }

        let installed = ClaudeHook.editedSettings(original, install: true, executable: exe)
        let prompts = groups(installed, "UserPromptSubmit")
        check(prompts.count == 2 && NSDictionary(dictionary: prompts[0]).isEqual(to: ["hooks": [foreign]]),
              "fremder Hook bleibt zuerst und unverändert")
        check(events.allSatisfy { clawdCount(installed, $0) == 1 }, "alle sieben Ereignisse haben genau einen Clawd-Hook")
        check(installed["theme"] as? String == "dark", "andere Einstellungen bleiben")
        check(groups(installed, "PreToolUse").first?["matcher"] as? String == "*", "PreToolUse gilt für alle Werkzeuge")
        check(groups(installed, "Stop").last?["matcher"] == nil, "Stop ohne matcher")
        let twice = ClaudeHook.editedSettings(installed, install: true, executable: exe)
        check(events.allSatisfy { clawdCount(twice, $0) == 1 }, "zweimal eintragen ergibt keine Doppelten")
        let removed = ClaudeHook.editedSettings(twice, install: false, executable: exe)
        check(NSDictionary(dictionary: removed).isEqual(to: original), "austragen stellt den Ausgangszustand her")
        check(ClaudeHook.editedSettings([:], install: false, executable: exe).isEmpty, "austragen ohne Hooks ändert nichts")
        let fresh = ClaudeHook.editedSettings([:], install: true, executable: exe)
        check(events.allSatisfy { clawdCount(fresh, $0) == 1 }, "eintragen in leere Einstellungen")
        check(ClaudeHook.editedSettings(fresh, install: false, executable: exe).isEmpty, "wieder austragen: leer")

        let command = ClaudeHook.command(executable: exe)
        check(command.contains("'\(exe)' --hook") && command.contains("exit 0") && command.hasSuffix(ClaudeHook.marker),
              "Hook-Befehl: Pfad, exit 0, Kennzeichen")
        check((try? ClaudeHook.jsonText(["b": 1, "a": ["x": "/p"]]))
              == "{\n    \"a\": {\n        \"x\": \"/p\"\n    },\n    \"b\": 1\n}\n",
              "JSON mit 4 Leerzeichen und \"key\": value")
        check((try? ClaudeHook.jsonText(["k": "a \" : b"]))?.contains(#""a \" : b""#) == true,
              "Doppelpunkte in Texten bleiben unberührt")
    }

    /// Hearts and the "!" must not cover a bubble's words ("Fer♥g!").
    private static func overlayLayout(_ check: Check) {
        let anchor = CGPoint(x: 110, y: 16)
        let bounds = NSRect(origin: .zero, size: Pet.overlaySize)
        let calling = Bubble(text: "Claude braucht dich!", spinner: false, until: .infinity)
        let box = OverlayArt.bubbleRect(calling, anchor: anchor, bounds: bounds)
        check(box.width > 100 && box.minY > anchor.y && bounds.contains(box), "Blase sitzt über dem Kopf im Overlay")
        let someBox = NSRect(x: 30, y: 23, width: 160, height: 23)
        let lifted = OverlayArt.effectAnchor(anchor, above: someBox)
        check(lifted.y >= someBox.maxY && lifted.x == anchor.x, "Herz und ! starten über der Blase")
        check(OverlayArt.effectAnchor(anchor, above: nil) == anchor, "ohne Blase starten sie am Kopf")
        let thinking = Bubble(text: "Liest…", spinner: true, until: .infinity)
        let thinkBox = OverlayArt.bubbleRect(thinking, anchor: CGPoint(x: 110.3, y: 16.4), bounds: bounds)
        let star = OverlayArt.starRect(in: thinkBox)
        check(star.width > 8 && thinkBox.contains(star) && star == star.integral,
              "der Stern sitzt in der Blase, auf ganzen Punkten (nicht verschwommen)")
    }

    /// Claude's activity counts like yours: no nap right after "Fertig!".
    private static func naps(_ check: Check) {
        check(Pet.napDue(userIdle: 200, sinceClaude: 200, claudeBusy: false), "alles still: Nickerchen")
        check(!Pet.napDue(userIdle: 200, sinceClaude: 10, claudeBusy: false), "Claude gerade fertig: wach bleiben")
        check(!Pet.napDue(userIdle: 200, sinceClaude: 200, claudeBusy: true), "Claude arbeitet: wach bleiben")
        check(!Pet.napDue(userIdle: 100, sinceClaude: 200, claudeBusy: false), "du warst eben noch da: wach bleiben")
    }

    /// Everything Clawd says fits in his bubble, and he doesn't say the same thing all the time.
    private static func texts(_ check: Check) {
        let bounds = NSRect(origin: .zero, size: Pet.overlaySize)
        func fits(_ text: String, spinner: Bool) -> Bool {
            let r = OverlayArt.bubbleRect(Bubble(text: text, spinner: spinner, until: 0),
                                          anchor: CGPoint(x: bounds.midX, y: 16), bounds: bounds)
            return r.minX >= bounds.minX + 4 && r.maxX <= bounds.maxX - 4
        }
        let tools = ["Read", "Edit", "Bash", "Grep", "WebFetch", "TodoWrite"].compactMap { ClaudeWatch.verb(forTool: $0) }
        let reactions = [("angeklickt", Words.clicked), ("aufgeweckt", Words.woken), ("hochgehoben", Words.lifted),
                         ("geworfen", Words.thrown), ("gelandet", Words.landed)]
        let said = Words.greetings + Words.done + Words.calls + reactions.flatMap { $0.1 }
        let tooWide = (Words.verbs.map { $0 + "…" } + tools).filter { !fits($0, spinner: true) }
            + said.filter { !fits($0, spinner: false) }
        check(tooWide.isEmpty, "jede Sprechblase passt ins Bild" + (tooWide.isEmpty ? "" : ", zu breit: \(tooWide)"))
        for (name, list) in [("Denkwörter", Words.verbs), ("Grüße", Words.greetings),
                             ("Fertig-Sprüche", Words.done), ("Rufe", Words.calls)] + reactions {
            check(Set(list).count == list.count && !list.contains(""), "\(name): nichts doppelt oder leer")
        }
        check(Words.verbs.allSatisfy { !$0.hasSuffix("…") }, "Denkwörter ohne eigene Pünktchen (die kommen dazu)")
        check(Words.verbs.count >= 35 && Words.greetings.count >= 10, "mehr Denkwörter und Grüße")
        check(Words.done.count >= 4 && Words.calls.count >= 3, "Abwechslung bei „Fertig!“ und „Claude braucht dich!“")
        for (name, list) in reactions {
            check(list.count >= 4, "\(name): mindestens 4 Sprüche")
        }
    }

    /// Only real throws and hard landings get a word; letting go gently or a little hop don't.
    private static func reactions(_ check: Check) {
        check(Pet.isHardLanding(impact: 2000) && !Pet.isHardLanding(impact: 560), "harte Landung: „Uff!“, Hüpfer: nichts")
        check(Pet.isThrow(CGVector(dx: 1500, dy: 400)), "richtiger Wurf: „Wuiii!“")
        check(!Pet.isThrow(CGVector(dx: 200, dy: -150)) && !Pet.isThrow(.zero), "sanft loslassen: nichts")
    }
}

// MARK: - Start

@main
struct ClawdApp {
    @MainActor
    static func main() {
        let args = CommandLine.arguments
        if args.contains("--hook") {                 // called by Claude Code: be quick, quiet and always succeed
            ClaudeHook.forward(FileHandle.standardInput.readDataToEndOfFile())
            exit(0)
        }
        func value(after flag: String) -> String? {
            guard let i = args.firstIndex(of: flag), i + 1 < args.count else { return nil }
            return args[i + 1]
        }
        if args.contains("--unittest") {
            exit(UnitTests.run() == 0 ? 0 : 1)
        }
        if let mode = value(after: "--claude-hooks") {
            finish {
                if ["an", "on", "aus", "off"].contains(mode) {
                    let executable = Bundle.main.executablePath ?? CommandLine.arguments[0]
                    try ClaudeHook.setInstalled(mode == "an" || mode == "on", executable: executable)
                }
                let events = ClaudeHook.installedEvents()
                print(events.isEmpty ? "Claude-Code-Hooks: aus"
                                     : "Claude-Code-Hooks: an (\(events.count) Ereignisse: \(events.joined(separator: ", ")))")
            }
        }
        if let path = value(after: "--render-iconset") {
            finish { try Icons.writeIconset(to: URL(fileURLWithPath: path)) }
        }
        if let path = value(after: "--render-sheet") {
            finish { try Icons.writeSheet(to: URL(fileURLWithPath: path)) }
        }
        if let mode = value(after: "--login-item") {
            finish {
                if mode == "on" || mode == "off" { try LoginItem.set(mode == "on") }
                print("Autostart: \(LoginItem.statusText)")
            }
        }

        let app = NSApplication.shared
        app.setActivationPolicy(.accessory)
        let world = World()
        app.delegate = world
        withExtendedLifetime(world) { app.run() }
    }

    private static func finish(_ job: () throws -> Void) -> Never {
        do {
            try job()
            exit(0)
        } catch {
            FileHandle.standardError.write(Data("Fehler: \(error)\n".utf8))
            exit(1)
        }
    }
}
