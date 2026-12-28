package app.selfmanager.android

import android.Manifest
import android.app.Activity
import android.content.ClipData
import android.content.ClipboardManager
import android.content.ContentValues
import android.content.Intent
import android.media.MediaScannerConnection
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.os.PowerManager
import android.provider.MediaStore
import android.provider.Settings
import android.view.inputmethod.InputMethodManager
import android.webkit.WebView
import androidx.core.content.ContextCompat
import androidx.core.content.FileProvider
import app.tauri.PermissionState
import app.tauri.annotation.Command
import app.tauri.annotation.Permission
import app.tauri.annotation.PermissionCallback
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.io.File
import org.json.JSONArray
import org.json.JSONObject

@TauriPlugin(
  permissions = [
    Permission(strings = [Manifest.permission.WRITE_EXTERNAL_STORAGE], alias = "downloads"),
    Permission(strings = ["android.permission.ACCESS_LOCAL_NETWORK"], alias = "localNetwork"),
  ],
)
class PhonePlugin(private val activity: Activity) : Plugin(activity) {
  private val nearby = NearbyLock("SelfManager:nearby")

  private var page: WebView? = null

  override fun load(webView: WebView) {
    page = webView
    nearby.hold(activity)
  }

  override fun onResume() {
    nearby.hold(activity)
  }

  override fun onStop() {
    nearby.release()
  }

  private fun localNetworkAllowed() =
    Build.VERSION.SDK_INT < 37 || getPermissionState("localNetwork") == PermissionState.GRANTED

  private fun answerLocalNetwork(invoke: Invoke) {
    invoke.resolve(JSObject().apply { put("allowed", localNetworkAllowed()) })
  }

  @Command
  fun localNetwork(invoke: Invoke) {
    if (localNetworkAllowed() || !invoke.getArgs().optBoolean("ask")) answerLocalNetwork(invoke)
    else requestPermissionForAlias("localNetwork", invoke, "localNetworkAnswered")
  }

  @PermissionCallback
  fun localNetworkAnswered(invoke: Invoke) {
    answerLocalNetwork(invoke)
  }

  @Command
  fun showWidget(invoke: Invoke) {
    MatrixWidget.save(activity.applicationContext, invoke.getRawArgs())
    invoke.resolve()
  }

  @Command
  fun showNotes(invoke: Invoke) {
    val context = activity.applicationContext
    NoteStore.save(context, invoke.getArgs())
    NoteListWidget.redraw(context)
    NoteWidget.redraw(context)
    invoke.resolve()
  }

  @Command
  fun pinnedNotes(invoke: Invoke) {
    invoke.resolve(JSObject().apply { put("ids", JSONArray(NoteStore.pinned(activity.applicationContext))) })
  }

  @Command
  fun pinNote(invoke: Invoke) {
    val added = NoteWidget.pin(activity, invoke.getArgs().getJSONObject("note"))
    invoke.resolve(JSObject().apply { put("added", added) })
  }

  @Command
  fun noteTarget(invoke: Invoke) {
    invoke.resolve(JSObject().apply { put("target", NoteTarget.take() ?: JSONObject.NULL) })
  }

  @Command
  fun showKeyboard(invoke: Invoke) {
    activity.runOnUiThread {
      page?.let {
        it.requestFocus()
        activity.getSystemService(InputMethodManager::class.java).showSoftInput(it, 0)
      }
      invoke.resolve()
    }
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
    saveShared(invoke)
  }

  @Command
  fun saveToPictures(invoke: Invoke) {
    saveShared(invoke)
  }

  @Command
  fun copyImage(invoke: Invoke) {
    try {
      val file = File(invoke.getArgs().getString("from"))
      val uri = FileProvider.getUriForFile(activity, "${activity.packageName}.fileprovider", file)
      val clip = ClipData.newUri(activity.contentResolver, "Self Manager", uri)
      activity.getSystemService(ClipboardManager::class.java).setPrimaryClip(clip)
      invoke.resolve()
    } catch (e: Exception) {
      invoke.reject(e.message ?: "cannot copy the image")
    }
  }

  @Command
  fun clipboardImage(invoke: Invoke) {
    val to = File(invoke.getArgs().getString("to"))
    val clip = activity.getSystemService(ClipboardManager::class.java).primaryClip
    val resolver = activity.contentResolver
    Thread {
      try {
        val uri = (0 until (clip?.itemCount ?: 0)).firstNotNullOfOrNull { i ->
          clip?.getItemAt(i)?.uri?.takeIf { resolver.getType(it)?.startsWith("image/") == true }
        }
        uri?.let { from ->
          (resolver.openInputStream(from) ?: error("cannot open the image")).use { input ->
            to.outputStream().use { input.copyTo(it) }
          }
        }
        invoke.resolve(JSObject().apply { put("found", uri != null) })
      } catch (e: Exception) {
        invoke.reject(e.message ?: "cannot read the copied image")
      }
    }.start()
  }

  private fun saveShared(invoke: Invoke) {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q && getPermissionState("downloads") != PermissionState.GRANTED) {
      requestPermissionForAlias("downloads", invoke, "downloadsPermission")
    } else {
      writeShared(invoke)
    }
  }

  @PermissionCallback
  fun downloadsPermission(invoke: Invoke) {
    if (getPermissionState("downloads") == PermissionState.GRANTED) writeShared(invoke)
    else invoke.reject("storage permission refused")
  }

  private fun writeShared(invoke: Invoke) {
    val from = File(invoke.getArgs().getString("from"))
    val name = invoke.getArgs().getString("name")
    val picture = invoke.getArgs().optString("mime")
    try {
      if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) {
        val folder = if (picture.isEmpty()) Environment.DIRECTORY_DOWNLOADS else Environment.DIRECTORY_PICTURES
        val dir = Environment.getExternalStoragePublicDirectory(folder)
        dir.mkdirs()
        val saved = from.copyTo(File(dir, name))
        if (picture.isNotEmpty()) MediaScannerConnection.scanFile(activity, arrayOf(saved.path), arrayOf(picture), null)
      } else {
        val resolver = activity.contentResolver
        val values = ContentValues().apply {
          put(MediaStore.Downloads.DISPLAY_NAME, name)
          put(MediaStore.Downloads.MIME_TYPE, picture.ifEmpty { "application/octet-stream" })
          if (picture.isNotEmpty()) put(MediaStore.Downloads.RELATIVE_PATH, "${Environment.DIRECTORY_PICTURES}/Self Manager")
          put(MediaStore.Downloads.IS_PENDING, 1)
        }
        val collection =
          if (picture.isEmpty()) MediaStore.Downloads.EXTERNAL_CONTENT_URI else MediaStore.Images.Media.EXTERNAL_CONTENT_URI
        val uri = resolver.insert(collection, values) ?: error("no shared folder")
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
      invoke.reject(e.message ?: "cannot save the file")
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
