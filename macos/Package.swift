// swift-tools-version: 5.10
import PackageDescription

let package = Package(
    name: "Kangaroo",
    platforms: [.macOS(.v14)],
    products: [.executable(name: "Kangaroo", targets: ["Kangaroo"])],
    targets: [
        .executableTarget(name: "Kangaroo", resources: [.process("Resources")]),
        .testTarget(name: "KangarooTests", dependencies: ["Kangaroo"]),
    ]
)
