package app.selfmanager.android

import android.Manifest
import android.app.Activity
import android.content.ContentValues
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.os.PowerManager
import android.provider.MediaStore
import android.provider.Settings
import androidx.core.content.ContextCompat
import app.tauri.PermissionState
import app.tauri.annotation.Command
import app.tauri.annotation.Permission
import app.tauri.annotation.PermissionCallback
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.Plugin
import java.io.File

@TauriPlugin(permissions = [Permission(strings = [Manifest.permission.WRITE_EXTERNAL_STORAGE], alias = "downloads")])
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

  /** Android 9 and older ask for the storage permission first; newer versions need none. */
  @Command
  fun saveToDownloads(invoke: Invoke) {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q && getPermissionState("downloads") != PermissionState.GRANTED) {
      requestPermissionForAlias("downloads", invoke, "downloadsPermission")
    } else {
      writeToDownloads(invoke)
    }
  }

  @PermissionCallback
  fun downloadsPermission(invoke: Invoke) {
    if (getPermissionState("downloads") == PermissionState.GRANTED) writeToDownloads(invoke)
    else invoke.reject("storage permission refused")
  }

  private fun writeToDownloads(invoke: Invoke) {
    val from = File(invoke.getArgs().getString("from"))
    val name = invoke.getArgs().getString("name")
    try {
      if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) {
        val dir = Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS)
        dir.mkdirs()
        from.copyTo(File(dir, name))
      } else {
        val resolver = activity.contentResolver
        val values = ContentValues().apply {
          put(MediaStore.Downloads.DISPLAY_NAME, name)
          put(MediaStore.Downloads.MIME_TYPE, "application/octet-stream")
          put(MediaStore.Downloads.IS_PENDING, 1)
        }
        val uri = resolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values) ?: error("no Downloads folder")
        try {
          (resolver.openOutputStream(uri) ?: error("cannot open the new file")).use { out ->
            from.inputStream().use { it.copyTo(out) }
          }
          values.clear()
          values.put(MediaStore.Downloads.IS_PENDING, 0)
          resolver.update(uri, values, null, null)
        } catch (e: Exception) {
          resolver.delete(uri, null, null)
          throw e
        }
      }
      invoke.resolve()
    } catch (e: Exception) {
      invoke.reject(e.message ?: "cannot save to Downloads")
    }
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
