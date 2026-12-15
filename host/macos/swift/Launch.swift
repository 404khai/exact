// App-owned work starts on the main actor before any window or store opens.
@MainActor protocol ExactLaunchPart {
  static func launch() throws -> () -> Void
}

struct MacLaunchParts {
  private var cleanup: [() -> Void] = []

  @MainActor mutating func start() -> Bool {
    for part in macLaunchParts {
      do {
        cleanup.append(try part.launch())
      } catch {
        stop()
        fputs("exact-macos: could not start \(part): \(error)\n", stderr)
        return false
      }
    }
    return true
  }

  @MainActor mutating func stop() {
    while let close = cleanup.popLast() { close() }
  }
}
