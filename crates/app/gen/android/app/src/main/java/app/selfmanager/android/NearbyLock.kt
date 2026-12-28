package app.selfmanager.android

import android.content.Context
import android.net.wifi.WifiManager

class NearbyLock(private val name: String) {
  private var lock: WifiManager.MulticastLock? = null

  fun hold(context: Context) {
    if (lock != null) return
    try {
      val wifi = context.applicationContext.getSystemService(Context.WIFI_SERVICE) as WifiManager
      lock = wifi.createMulticastLock(name).apply {
        setReferenceCounted(false)
        acquire()
      }
    } catch (_: Exception) {
    }
  }

  fun release() {
    lock?.release()
    lock = null
  }
}
