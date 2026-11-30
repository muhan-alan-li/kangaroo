import Foundation
import XCTest
@testable import Kangaroo

final class ServerIntegrationTests: XCTestCase {
    @MainActor
    func testProfileAndPreferencesRoundTripThroughRust() async throws {
        guard let path = ProcessInfo.processInfo.environment["KANGAROO_TEST_SERVER"] else {
            throw XCTSkip("Run make test-swift to provide the Rust server.")
        }
        let executable = URL(fileURLWithPath: path)
        let root = URL(fileURLWithPath: "/tmp/kangaroo-test-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: root) }
        let socketPath = root.appendingPathComponent("test.sock").path
        let workspace = Workspace(root: root, socketPath: socketPath, server: nil)

        let server = Process()
        server.executableURL = executable
        server.arguments = ["--headless", "--socket", socketPath, "--db", root.appendingPathComponent("test.db").path]
        server.currentDirectoryURL = root
        var environment = ProcessInfo.processInfo.environment
        environment["KANGAROO_ROOT"] = root.path
        // Keep the test away from the user's Keychain and any live provider call.
        environment["DEEPSEEK_API_KEY"] = "test-placeholder"
        server.environment = environment
        try server.run()
        defer { if server.isRunning { server.terminate(); server.waitUntilExit() } }

        let model = AppModel(arguments: [])
        model.start(in: workspace)
        try await eventually("initial snapshot") { model.snapshot != nil }
        XCTAssertTrue(model.setupRequired)
        XCTAssertEqual(model.appearance, .system)

        var profile = Profile()
        profile.candidate.name = "Test Candidate"
        profile.targets.titles = ["Software Engineer"]
        profile.places.current_city = "Vancouver, British Columbia, Canada"
        let resume = String(repeating: "Fixture resume section.\n", count: 7_000)
        model.saveProfile(profile, resumeText: resume)
        try await eventually("profile acknowledgment") { model.profileSave == .saved }
        XCTAssertFalse(model.setupRequired)
        XCTAssertEqual(model.snapshot?.profile?.candidate.name, "Test Candidate")
        model.loadResume()
        try await eventually("resume reply") { model.resumeText?.trimmingCharacters(in: .newlines) == resume.trimmingCharacters(in: .newlines) }

        model.setAppearance(.dark)
        model.setShortcuts(scan: "cmd-shift-r", filter: "alt-cmd-f")
        try await eventually("merged settings snapshot") {
            model.snapshot?.settings["tint"] == .string("dark")
                && model.snapshot?.settings["shortcuts"] == .array([.string("cmd-shift-r"), .string("alt-cmd-f")])
        }

        let reopened = AppModel(arguments: [])
        reopened.start(in: workspace)
        try await eventually("saved settings on a fresh connection") {
            reopened.snapshot?.profile?.isComplete == true
                && reopened.appearance == .dark
                && reopened.scanShortcut == "cmd-shift-r"
                && reopened.filterShortcut == "alt-cmd-f"
        }

        reopened.setAppearance(.system)
        try await eventually("system appearance broadcast") {
            model.appearance == .system && model.snapshot?.settings["tint"] == .string("system")
        }
    }

    @MainActor
    private func eventually(_ description: String, condition: () -> Bool) async throws {
        for _ in 0..<100 {
            if condition() { return }
            try await Task.sleep(for: .milliseconds(50))
        }
        throw IntegrationFailure.timedOut(description)
    }

    private enum IntegrationFailure: Error {
        case timedOut(String)
    }
}
