package app.repubdroid.saf

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.provider.OpenableColumns
import androidx.activity.result.ActivityResult
import androidx.appcompat.app.AppCompatActivity
import app.tauri.annotation.ActivityCallback
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.io.File
import java.io.FileInputStream
import java.io.FileOutputStream
import java.util.UUID
import java.util.concurrent.Executors

@InvokeArg
class SaveOverwriteArgs {
    lateinit var uri: String
    lateinit var sourcePath: String
}

@InvokeArg
class SaveAsCopyArgs {
    lateinit var sourcePath: String
    lateinit var suggestedName: String
}

/**
 * Plugin SAF mínimo para RePubDroid.
 *
 * - No separa descriptores de archivo del proveedor (evita el bug de 0 bytes y fugas en la nube).
 * - Usa `ACTION_OPEN_DOCUMENT` y `ACTION_CREATE_DOCUMENT` (no `ACTION_GET_CONTENT`).
 * - Copia mediante `InputStream`/`OutputStream` cerrados con `.use {}` + `fd.sync()` en hilo de I/O.
 */
@TauriPlugin
class RepubDroidSafPlugin(private val activity: Activity) : Plugin(activity) {
    private val ioExecutor = Executors.newSingleThreadExecutor()
    private val maxOpenBytes = 512L * 1024L * 1024L
    private var pendingCopySource: File? = null

    override fun onPause(activity: AppCompatActivity) {
        super.onPause(activity)
        trigger("pause", JSObject())
    }

    @Command
    fun openDocument(invoke: Invoke) {
        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
            addCategory(Intent.CATEGORY_OPENABLE)
            // Usamos "*/*" porque muchos proveedores etiquetan `.epub` como octet-stream.
            // Rust valida los bytes reales del ZIP/mimetype/container.
            type = "*/*"
            addFlags(
                Intent.FLAG_GRANT_READ_URI_PERMISSION or
                    Intent.FLAG_GRANT_WRITE_URI_PERMISSION or
                    Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION,
            )
        }
        startActivityForResult(invoke, intent, "openDocumentResult")
    }

    @ActivityCallback
    private fun openDocumentResult(invoke: Invoke, result: ActivityResult) {
        if (result.resultCode != Activity.RESULT_OK) {
            invoke.resolve(JSObject().apply { put("canceled", true) })
            return
        }
        val data = result.data
        val uri = data?.data
        if (uri == null || uri.scheme != "content") {
            invoke.reject("No se recibió un documento válido del selector.")
            return
        }

        val flags = data.flags
        val wantsWrite = (flags and Intent.FLAG_GRANT_WRITE_URI_PERMISSION) != 0
        var canWrite = wantsWrite

        // Intentar persistir permisos de lectura y escritura cuando el proveedor lo soporta.
        try {
            val persistMask = if (wantsWrite) {
                Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION
            } else {
                Intent.FLAG_GRANT_READ_URI_PERMISSION
            }
            activity.contentResolver.takePersistableUriPermission(uri, persistMask)
        } catch (_: SecurityException) {
            if (wantsWrite) {
                try {
                    activity.contentResolver.takePersistableUriPermission(
                        uri,
                        Intent.FLAG_GRANT_READ_URI_PERMISSION,
                    )
                    canWrite = false
                } catch (_: SecurityException) {
                    // Algunos proveedores solo otorgan permiso temporal.
                }
            }
        }

        val displayName = queryDisplayName(uri) ?: "libro.epub"
        val sessionId = UUID.randomUUID().toString()
        val sessionDir = File(activity.filesDir, "sessions/$sessionId")
        val targetFile = File(sessionDir, "original.epub")

        ioExecutor.execute {
            try {
                if (!sessionDir.exists() && !sessionDir.mkdirs()) {
                    invoke.reject("No se pudo crear la carpeta privada de sesión.")
                    return@execute
                }
                val stream = activity.contentResolver.openInputStream(uri)
                    ?: run {
                        runCatching { sessionDir.deleteRecursively() }
                        invoke.reject("No se pudo leer el archivo seleccionado.")
                        return@execute
                    }
                stream.use { input ->
                    FileOutputStream(targetFile, false).use { output ->
                        val buf = ByteArray(32 * 1024)
                        var total = 0L
                        while (true) {
                            val n = input.read(buf)
                            if (n <= 0) break
                            total += n
                            if (total > maxOpenBytes) {
                                throw IllegalStateException("El archivo supera el límite permitido (512 MB).")
                            }
                            output.write(buf, 0, n)
                        }
                        output.flush()
                        output.fd.sync()
                    }
                }
                val ret = JSObject().apply {
                    put("canceled", false)
                    put("sessionId", sessionId)
                    put("displayName", displayName)
                    put("uri", uri.toString())
                    put("canWrite", canWrite)
                    put("sessionDir", sessionDir.absolutePath)
                }
                invoke.resolve(ret)
            } catch (ex: Exception) {
                runCatching { sessionDir.deleteRecursively() }
                invoke.reject("Error copiando el EPUB: ${ex.message ?: ex.javaClass.simpleName}")
            }
        }
    }

    @Command
    fun saveOverwrite(invoke: Invoke) {
        val args = invoke.parseArgs(SaveOverwriteArgs::class.java)
        val source = validatePrivateSource(args.sourcePath)
            ?: run {
                invoke.reject("Ruta temporal inválida o fuera del almacenamiento privado.")
                return
            }
        val uri = Uri.parse(args.uri)
        if (uri.scheme != "content") {
            invoke.reject("El destino no es una URI de documento válida.")
            return
        }

        ioExecutor.execute {
            try {
                writeFileToUri(source, uri)
                invoke.resolve(
                    JSObject().apply {
                        put("canceled", false)
                        put("uri", args.uri)
                    },
                )
            } catch (ex: Exception) {
                invoke.reject(
                    "No se pudo sobrescribir el original (${ex.message ?: ex.javaClass.simpleName}). Tu respaldo local sigue intacto; prueba «Guardar como copia nueva».",
                )
            }
        }
    }

    @Command
    fun saveAsCopy(invoke: Invoke) {
        val args = invoke.parseArgs(SaveAsCopyArgs::class.java)
        val source = validatePrivateSource(args.sourcePath)
            ?: run {
                invoke.reject("Ruta temporal inválida o fuera del almacenamiento privado.")
                return
            }
        pendingCopySource = source

        val safeName = args.suggestedName
            .replace(Regex("[\\\\/:*?\"<>|\\x00-\\x1F]"), "_")
            .ifBlank { "libro-editado.epub" }

        val intent = Intent(Intent.ACTION_CREATE_DOCUMENT).apply {
            addCategory(Intent.CATEGORY_OPENABLE)
            type = "application/epub+zip"
            putExtra(Intent.EXTRA_TITLE, safeName)
        }
        startActivityForResult(invoke, intent, "saveAsCopyResult")
    }

    @ActivityCallback
    private fun saveAsCopyResult(invoke: Invoke, result: ActivityResult) {
        val source = pendingCopySource
        pendingCopySource = null

        if (result.resultCode != Activity.RESULT_OK) {
            invoke.resolve(JSObject().apply { put("canceled", true) })
            return
        }
        val destUri = result.data?.data
        if (destUri == null || destUri.scheme != "content" || source == null || !source.exists()) {
            invoke.reject("No se pudo obtener el destino para guardar la copia.")
            return
        }

        val displayName = queryDisplayName(destUri) ?: "libro-editado.epub"
        ioExecutor.execute {
            try {
                writeFileToUri(source, destUri)
                try {
                    activity.contentResolver.takePersistableUriPermission(
                        destUri,
                        Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION,
                    )
                } catch (_: SecurityException) {
                    // Opcional: si el proveedor no admite persistencia, igual quedó guardado.
                }
                invoke.resolve(
                    JSObject().apply {
                        put("canceled", false)
                        put("uri", destUri.toString())
                        put("displayName", displayName)
                    },
                )
            } catch (ex: Exception) {
                invoke.reject("Error guardando la copia: ${ex.message ?: ex.javaClass.simpleName}")
            }
        }
    }

    private fun validatePrivateSource(path: String): File? {
        val rootCanonical = activity.filesDir.canonicalPath + File.separator
        val candidate = File(path)
        val canonical = candidate.canonicalPath
        if (!canonical.startsWith(rootCanonical) || !candidate.isFile) {
            return null
        }
        return candidate
    }

    private fun writeFileToUri(source: File, destUri: Uri) {
        val expectedBytes = source.length()
        val resolver = activity.contentResolver
        // Usar exclusivamente modo "wt" sobre ParcelFileDescriptor mantenido abierto durante la copia
        // y sincronizado con fd.sync(), evitando dejar basura al final en archivos que se achican.
        val pfd = resolver.openFileDescriptor(destUri, "wt")
            ?: throw IllegalStateException("El proveedor no permitió truncar/escribir el destino.")

        pfd.use { descriptor ->
            FileOutputStream(descriptor.fileDescriptor).use { output ->
                FileInputStream(source).use { input ->
                    val written = input.copyTo(output, bufferSize = 32 * 1024)
                    if (written != expectedBytes) {
                        throw IllegalStateException("Escritura incompleta ($written de $expectedBytes bytes).")
                    }
                }
                output.flush()
                descriptor.fileDescriptor.sync()
            }
        }
    }

    private fun queryDisplayName(uri: Uri): String? {
        return try {
            activity.contentResolver.query(
                uri,
                arrayOf(OpenableColumns.DISPLAY_NAME),
                null,
                null,
                null,
            )?.use { cursor ->
                if (cursor.moveToFirst()) {
                    val idx = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                    if (idx >= 0) cursor.getString(idx) else null
                } else {
                    null
                }
            }
        } catch (_: Exception) {
            null
        }
    }
}
