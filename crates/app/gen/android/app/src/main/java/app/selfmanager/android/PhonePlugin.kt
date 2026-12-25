package app.selfmanager.android

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.os.PowerManager
import android.provider.Settings
import androidx.core.content.ContextCompat
import app.tauri.annotation.Command
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.Plugin

@TauriPlugin
class PhonePlugin(private val activity: Activity) : Plugin(activity) {
  @Command
  fun showWidget(invoke: Invoke) {
    MatrixWidget.save(activity.applicationContext, invoke.getRawArgs())
    invoke.resolve()
  }

  @Command
  fun systemBars(invoke: Invoke) {
    SystemBars.save(activity, invoke.getArgs().optBoolean("dark_page"))
    invoke.resolve()
  }

  @Command
  fun scheduleReminders(invoke: Invoke) {
    Reminders.replace(activity.applicationContext, invoke.getArgs().getJSONArray("reminders"))
    invoke.resolve()
  }

  @Command
  fun backgroundSync(invoke: Invoke) {
    val context = activity.applicationContext
    val intent = Intent(context, SyncService::class.java)
    try {
      if (invoke.getArgs().optBoolean("on")) {
        ContextCompat.startForegroundService(context, intent)
      } else {
        context.stopService(intent)
      }
      invoke.resolve()
    } catch (e: Exception) {
      invoke.reject(e.message ?: "background sync failed")
    }
  }

  @Command
  fun requestBatteryExemption(invoke: Invoke) {
    val power = activity.getSystemService(PowerManager::class.java)
    if (!power.isIgnoringBatteryOptimizations(activity.packageName)) {
      try {
        activity.startActivity(
          Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, Uri.parse("package:${activity.packageName}")),
        )
      } catch (_: Exception) {
      }
    }
    invoke.resolve()
  }
}
