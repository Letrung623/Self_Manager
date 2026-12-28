package app.selfmanager.android

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.os.Bundle
import androidx.activity.enableEdgeToEdge
import androidx.core.view.WindowCompat

class MainActivity : TauriActivity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
    SystemBars.apply(this)
    if (savedInstanceState == null) NoteTarget.keep(intent)
  }

  override fun onNewIntent(intent: Intent) {
    super.onNewIntent(intent)
    NoteTarget.keep(intent)
  }
}

internal object SystemBars {
  private const val PREFS = "system_bars"
  private const val DARK_PAGE = "dark_page"

  fun save(activity: Activity, darkPage: Boolean) {
    activity.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().putBoolean(DARK_PAGE, darkPage).apply()
    activity.runOnUiThread { apply(activity) }
  }

  fun apply(activity: Activity) {
    val darkPage = activity.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getBoolean(DARK_PAGE, false)
    WindowCompat.getInsetsController(activity.window, activity.window.decorView).apply {
      isAppearanceLightStatusBars = !darkPage
      isAppearanceLightNavigationBars = !darkPage
    }
  }
}
