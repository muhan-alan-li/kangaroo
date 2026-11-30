import AppKit
import SwiftUI

@main
@MainActor
struct KangarooApp: App {
    @StateObject private var model = AppModel()

    var body: some Scene {
        Window("Kangaroo", id: "dashboard") {
            DashboardScene(model: model)
                .preferredColorScheme(model.appearance.colorScheme)
                .frame(minWidth: 850, minHeight: 550)
                .ignoresSafeArea(.container, edges: .top)
                .task {
                    if let url = Bundle.main.url(forResource: "AppIcon", withExtension: "png") {
                        NSApp.applicationIconImage = NSImage(contentsOf: url)
                    }
                    model.start()
                }
        }
        .defaultSize(width: 1240, height: 780)
        .windowStyle(.hiddenTitleBar)
        .commands { PostingCommands(model: model) }

        Settings {
            SettingsView(model: model)
                .preferredColorScheme(model.appearance.colorScheme)
                .task { model.start() }
        }
    }
}

private struct DashboardScene: View {
    @ObservedObject var model: AppModel
    @Environment(\.openSettings) private var openSettings
    @Environment(\.openWindow) private var openWindow
    @State private var processedArguments = false

    var body: some View {
        DashboardView(model: model)
            .onAppear {
                guard !processedArguments else { return }
                processedArguments = true
                if ProcessInfo.processInfo.arguments.contains("--settings") { openSettings() }
            }
            .onOpenURL { url in
                guard url.scheme == "kangaroo" else { return }
                if url.host == "settings" { openSettings() }
                else if url.host == "dashboard" { openWindow(id: "dashboard") }
            }
    }
}

private struct PostingCommands: Commands {
    @ObservedObject var model: AppModel

    var body: some Commands {
        CommandMenu("Postings") {
            let scan = SettingsShortcut.scan(model.scanShortcut)
            Button("Scan Now") { model.scan() }
                .keyboardShortcut(scan.key, modifiers: scan.modifiers)
                .disabled(model.connection != .connected || model.snapshot == nil || model.setupRequired || isScanning)
        }
    }

    private var isScanning: Bool {
        if case .running = model.scanState { return true }
        return false
    }
}

enum AppAppearance: String, CaseIterable {
    case system, light, dark

    var colorScheme: ColorScheme? {
        switch self {
        case .system: nil
        case .light: .light
        case .dark: .dark
        }
    }
}
