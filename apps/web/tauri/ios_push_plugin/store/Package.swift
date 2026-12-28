// swift-tools-version:5.9
import PackageDescription

let package = Package(
    name: "PendingPushStore",
    products: [
        .library(name: "PendingPushStore", targets: ["PendingPushStore"]),
        .library(name: "RoxActivityModel", targets: ["RoxActivityModel"]),
    ],
    targets: [
        .target(name: "PendingPushStore"),
        .target(name: "RoxActivityModel"),
        .testTarget(name: "RoxActivityModelTests", dependencies: ["RoxActivityModel"]),
        .testTarget(name: "PendingPushStoreTests", dependencies: ["PendingPushStore"]),
    ]
)
