// swift-tools-version:5.9
import PackageDescription

let package = Package(
    name: "MathsBar",
    platforms: [.macOS(.v14)],
    targets: [
        .executableTarget(name: "MathsBar", path: "Sources/MathsBar")
    ]
)
