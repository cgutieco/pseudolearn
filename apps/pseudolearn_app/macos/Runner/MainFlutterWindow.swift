import Cocoa
import FlutterMacOS

class MainFlutterWindow: NSWindow {
  override func awakeFromNib() {
    let flutterViewController = FlutterViewController()
    let windowFrame = self.frame
    self.contentViewController = flutterViewController
    self.setFrame(windowFrame, display: true)

    RegisterGeneratedPlugins(registry: flutterViewController)

    self.minSize = NSSize(width: 360, height: 480)
    #if DEBUG
    applyDemoWindowSize()
    #endif

    super.awakeFromNib()
  }
}

#if DEBUG
extension MainFlutterWindow {
  func applyDemoWindowSize() {
    guard let requested = ProcessInfo.processInfo.environment["PSEUDOLEARN_WINDOW_SIZE"] else { return }
    let sides = requested.split(separator: "x").compactMap { Double($0) }
    guard sides.count == 2 else { return }
    isRestorable = false
    setContentSize(NSSize(width: sides[0], height: sides[1]))
    center()
    level = .floating
  }
}
#endif
