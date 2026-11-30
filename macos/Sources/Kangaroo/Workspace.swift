import Foundation

struct Workspace {
    let root: URL
    let socketPath: String
    let server: URL?

    static func current() throws -> Workspace {
        let environment = ProcessInfo.processInfo.environment
        let files = FileManager.default
        let bundle = Bundle.main
        let cwd = URL(fileURLWithPath: files.currentDirectoryPath, isDirectory: true)
        let root: URL
        if let override = environment["KANGAROO_ROOT"] {
            root = URL(fileURLWithPath: override, isDirectory: true)
        } else if files.fileExists(atPath: cwd.appendingPathComponent("data/config/sources.yaml").path) {
            root = cwd
        } else {
            root = try files.url(
                for: .applicationSupportDirectory, in: .userDomainMask, appropriateFor: nil, create: true
            ).appendingPathComponent("Kangaroo", isDirectory: true)
            let config = root.appendingPathComponent("data/config", isDirectory: true)
            if let seed = bundle.resourceURL?.appendingPathComponent("config"),
               files.fileExists(atPath: seed.path), !files.fileExists(atPath: config.path) {
                try files.createDirectory(at: config.deletingLastPathComponent(), withIntermediateDirectories: true)
                do {
                    try files.copyItem(at: seed, to: config)
                } catch CocoaError.fileWriteFileExists {
                    // Another launch installed the same defaults.
                }
            }
        }

        let socketPath: String
        if let override = environment["KANGAROO_SOCKET_PATH"] {
            socketPath = URL(fileURLWithPath: override).standardizedFileURL.path
        } else {
            socketPath = root.appendingPathComponent("data/state/kangaroo.sock").path
        }
        let candidates = [
            bundle.executableURL?.deletingLastPathComponent().appendingPathComponent("kangaroo-server"),
            root.appendingPathComponent("target/debug/kangaroo-server"),
        ].compactMap { $0 }
        return Workspace(root: root, socketPath: socketPath, server: candidates.first {
            files.isExecutableFile(atPath: $0.path)
        })
    }

    func launchServer() throws -> Process {
        guard let server else { throw CocoaError(.fileNoSuchFile) }
        let process = Process()
        process.executableURL = server
        process.currentDirectoryURL = root
        var environment = ProcessInfo.processInfo.environment
        environment["KANGAROO_ROOT"] = root.path
        environment["KANGAROO_SOCKET_PATH"] = socketPath
        process.environment = environment
        try process.run()
        return process
    }
}
