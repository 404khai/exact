extension SceneVideoView {
  fileprivate func checkRetirement(_ url: URL) {
    let queue = AVQueuePlayer()
    player = queue
    playerLayer.player = queue
    looper = AVPlayerLooper(player: queue, templateItem: AVPlayerItem(url: url))
    isPaused = false
    isMuted = false
    installForegroundObserverIfNeeded()
    queue.play()
    let deadline = Date(timeIntervalSinceNow: 5)
    while queue.currentItem?.status != .readyToPlay && Date() < deadline {
      RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.01))
    }
    guard let item = queue.currentItem, item.status == .readyToPlay, queue.rate > 0 else {
      fatalError("the loop did not start")
    }

    stop(keepingDisplay: true)
    NotificationCenter.default.post(
      name: UIApplication.willEnterForegroundNotification, object: nil)
    precondition(queue.rate == 0 && !isAudiblyPlaying, "outgoing video resumed")
    precondition(
      playerLayer.player === queue && queue.currentItem === item && looper != nil,
      "dismissal lost the displayed frame")

    resetRecycledVideo()
    precondition(
      playerLayer.player == nil && queue.currentItem == nil && looper == nil,
      "recycling retained the previous video")
  }
}

@main
struct VideoRetirement {
  @MainActor static func main() throws {
    let clip = FileManager.default.temporaryDirectory.appendingPathComponent(
      UUID().uuidString + ".mp4")
    try Data(CLIP_BYTES).write(to: clip)
    defer { try? FileManager.default.removeItem(at: clip) }
    SceneVideoView(frame: CGRect(x: 0, y: 0, width: 64, height: 48)).checkRetirement(clip)
    print("video retirement passed")
  }
}
