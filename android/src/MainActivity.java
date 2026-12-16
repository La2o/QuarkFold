package io.github.la2o.quarkfold;

import android.app.Activity;
import android.content.*;
import android.content.res.AssetFileDescriptor;
import android.content.res.Configuration;
import android.database.Cursor;
import android.graphics.*;
import android.graphics.drawable.GradientDrawable;
import android.net.Uri;
import android.os.*;
import android.provider.*;
import android.system.ErrnoException;
import android.system.Os;
import android.system.OsConstants;
import android.view.*;
import android.widget.*;
import java.io.*;
import java.time.LocalDateTime;
import java.time.format.DateTimeFormatter;
import java.util.*;
import java.util.concurrent.*;
import java.util.concurrent.atomic.AtomicBoolean;

public final class MainActivity extends Activity {
  static {
    System.loadLibrary("quarkfold_android");
  }
  static native String runNative(String op, String input, String output,
      AtomicBoolean token, long available) throws IOException;
  static native void cancelNative(AtomicBoolean token);
  static final int PICK = 1, SAVE = 2, OPEN = 3, TREE = 4;
  private static final ExecutorService executor = Executors.newSingleThreadExecutor();
  private final List<Uri> selection = new ArrayList<>();
  private final List<View> actions = new ArrayList<>();
  private String extension = "qfold";
  private Uri current;
  private TextView status, archiveTitle, details;
  private LinearLayout archiveTools;
  private ProgressBar progress;
  private ScrollView scroll;
  private int paper, ink, muted, blue, tint, background;
  private boolean busy;
  private Button cancel;
  private AtomicBoolean active;

  private int dp(int v) {
    return Math.round(v * getResources().getDisplayMetrics().density);
  }
  private GradientDrawable shape(int color, int radius) {
    GradientDrawable d = new GradientDrawable();
    d.setColor(color);
    d.setCornerRadius(dp(radius));
    return d;
  }
  private LinearLayout block(LinearLayout parent, boolean card) {
    LinearLayout v = new LinearLayout(this);
    v.setOrientation(LinearLayout.VERTICAL);
    if (card) {
      v.setBackground(shape(paper, 20));
      int p = dp(18);
      v.setPadding(p, p, p, p);
    }
    if (parent != null) {
      LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(-1, -2);
      lp.topMargin = dp(14);
      parent.addView(v, lp);
    }
    return v;
  }
  private TextView label(LinearLayout parent, String text, int size, int color, boolean bold) {
    TextView v = new TextView(this);
    v.setText(text);
    v.setTextSize(size);
    v.setTextColor(color);
    if (bold)
      v.setTypeface(Typeface.create("sans-serif-medium", Typeface.NORMAL));
    v.setPadding(0, 0, 0, dp(5));
    parent.addView(v);
    return v;
  }
  private Button button(LinearLayout p, String name, boolean primary, Runnable fn) {
    Button b = new Button(this);
    b.setAllCaps(false);
    b.setText(name);
    b.setTextSize(15);
    b.setBackground(shape(primary ? 0xff215ed2 : tint, 13));
    b.setTextColor(primary ? Color.WHITE : blue);
    b.setElevation(0);
    LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(-1, dp(50));
    lp.topMargin = dp(10);
    b.setOnClickListener(v -> {
      try {
        fn.run();
      } catch (Exception e) {
        status.setText("Could not start · " + e.getMessage());
      }
    });
    p.addView(b, lp);
    actions.add(b);
    return b;
  }
  @Override
  public void onCreate(Bundle state) {
    super.onCreate(state);
    if (state != null) {
      extension = state.getString("format", "qfold");
      current = state.getParcelable("current");
      ArrayList<Uri> pending = state.getParcelableArrayList("sources");
      if (pending != null)
        selection.addAll(pending);
    }
    boolean night = (getResources().getConfiguration().uiMode & Configuration.UI_MODE_NIGHT_MASK)
        == Configuration.UI_MODE_NIGHT_YES;
    background = night ? 0xff101622 : 0xffeff4fb;
    paper = night ? 0xff1c2535 : Color.WHITE;
    ink = night ? 0xfff1f6ff : 0xff132744;
    muted = night ? 0xffb1bfd7 : 0xff526582;
    blue = night ? 0xff92bcff : 0xff184eae;
    tint = night ? 0xff273f62 : 0xffe7efff;
    scroll = new ScrollView(this);
    scroll.setBackgroundColor(background);
    scroll.setFillViewport(true);
    LinearLayout root = block(null, false);
    root.setPadding(dp(20), dp(18), dp(20), dp(30));
    scroll.addView(root);
    scroll.setOnApplyWindowInsetsListener((v, w) -> {
      v.setPadding(w.getSystemWindowInsetLeft(), w.getSystemWindowInsetTop(),
          w.getSystemWindowInsetRight(), w.getSystemWindowInsetBottom());
      return w;
    });
    if (!night)
      scroll.setSystemUiVisibility(
          View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR | View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR);
    setContentView(scroll);
    LinearLayout top = block(root, false);
    top.setOrientation(LinearLayout.HORIZONTAL);
    top.setGravity(Gravity.CENTER_VERTICAL);
    ImageView logo = new ImageView(this);
    logo.setImageResource(getApplicationInfo().icon);
    top.addView(logo, dp(44), dp(44));
    TextView brand = label(top, "QuarkFold", 26, ink, true);
    brand.setPadding(dp(10), 0, 0, 0);
    LinearLayout activity = block(root, false);
    status = label(activity, "Ready  ·  On-device compression", 14, muted, false);
    progress = new ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal);
    progress.setIndeterminate(true);
    progress.setVisibility(View.GONE);
    status.setAccessibilityLiveRegion(View.ACCESSIBILITY_LIVE_REGION_POLITE);
    activity.addView(progress, -1, dp(6));
    cancel = button(activity, "Cancel", false, this::requestCancel);
    actions.remove(cancel);
    cancel.setVisibility(View.GONE);
    LinearLayout create = block(root, true);
    label(create, "Create an archive", 21, ink, true);
    label(create, "Choose a format, then select one or more files.", 14, muted, false);
    RadioGroup formats = new RadioGroup(this);
    formats.setOrientation(RadioGroup.HORIZONTAL);
    for (String f : new String[] {"qfold", "zip", "7z"}) {
      RadioButton b = new RadioButton(this);
      b.setId(View.generateViewId());
      b.setText(f.equals("qfold") ? "QFold v6" : f.toUpperCase(Locale.ROOT));
      b.setTextColor(ink);
      b.setOnCheckedChangeListener((v, on) -> {
        if (on)
          extension = f;
      });
      formats.addView(b, new RadioGroup.LayoutParams(0, dp(52), f.equals("qfold") ? 1.45f : 1f));
      b.setChecked(f.equals(extension));
      actions.add(b);
    }
    create.addView(formats);
    button(create, "Choose files", true, () -> pick(PICK));
    LinearLayout open = block(root, true);
    label(open, "Open an archive", 21, ink, true);
    archiveTitle =
        label(open, "Browse contents, test integrity or extract files.", 14, muted, false);
    button(open, "Browse archives", false, () -> pick(OPEN));
    archiveTools = block(open, false);
    archiveTools.setVisibility(View.GONE);
    button(archiveTools, "Test archive", false, () -> work("test", null));
    button(archiveTools, "Extract to folder", true,
        () -> startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT_TREE), TREE));
    details = label(archiveTools, "", 14, ink, false);
    details.setPadding(0, dp(12), 0, 0);
    details.setTextIsSelectable(true);
    LinearLayout foot = block(root, false);
    label(foot, "QuarkFold by La2o   ·   Android preview", 13, muted, true);
    label(foot, "Uses private temporary storage. Allow room for both the source and the result.",
        13, muted, false);
    executor.execute(() -> {
      String notice;
      try {
        if (!JobStorage.recover(getCacheDir()))
          return;
        notice = "Removed interrupted job data. Check any saved files before retrying.";
      } catch (IOException e) {
        notice = "Could not clear temporary files. Check device storage.";
      }
      final String message = notice;
      runOnUiThread(() -> {
        if (!busy)
          status.setText(message);
      });
    });
  }
  @Override
  protected void onSaveInstanceState(Bundle state) {
    super.onSaveInstanceState(state);
    state.putString("format", extension);
    state.putParcelable("current", current);
    state.putParcelableArrayList("sources", new ArrayList<>(selection));
  }
  private void pick(int code) {
    Intent i = new Intent(Intent.ACTION_OPEN_DOCUMENT)
                   .addCategory(Intent.CATEGORY_OPENABLE)
                   .setType("*/*");
    i.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, code == PICK);
    startActivityForResult(i, code);
  }
  @Override
  protected void onActivityResult(int code, int result, Intent data) {
    super.onActivityResult(code, result, data);
    if (result != RESULT_OK || data == null || busy) {
      selection.clear();
      return;
    }
    Uri uri = data.getData();
    if (code == PICK) {
      selection.clear();
      ClipData clips = data.getClipData();
      if (clips != null) {
        for (int i = 0; i < clips.getItemCount(); i++) selection.add(clips.getItemAt(i).getUri());
      } else if (uri != null)
        selection.add(uri);
      if (!selection.isEmpty()) {
        // A cancelled save may leave an empty document. Some providers put a
        // collision suffix after the extension, making the result unreadable.
        String stamp = LocalDateTime.now().format(
            DateTimeFormatter.ofPattern("yyyyMMdd-HHmmss-SSS", Locale.ROOT));
        String mime = extension.equals("zip") ? "application/zip"
            : extension.equals("7z") ? "application/x-7z-compressed"
                                     : "application/octet-stream";
        Intent save = new Intent(Intent.ACTION_CREATE_DOCUMENT)
                          .addCategory(Intent.CATEGORY_OPENABLE)
                          .setType(mime);
        save.putExtra(Intent.EXTRA_TITLE, "Archive-" + stamp + "." + extension);
        try {
          startActivityForResult(save, SAVE);
        } catch (ActivityNotFoundException e) {
          selection.clear();
          status.setText("No document provider is available for saving archives.");
        }
      }
    } else if (uri != null) {
      if (code == OPEN) {
        current = uri;
        archiveTools.setVisibility(View.GONE);
        work("list", null);
      } else if (code == SAVE)
        work("create", uri);
      else if (code == TREE)
        work("extract", uri);
    }
  }
  private String name(Uri uri, File storage) throws IOException {
    if (uri == null || !"content".equals(uri.getScheme()))
      throw new IOException("Choose a document");
    try (Cursor c = getContentResolver().query(
             uri, new String[] {OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE}, null, null, null)) {
      if (c == null || !c.moveToFirst())
        throw new IOException("Cannot read the file name");
      int size = c.getColumnIndex(OpenableColumns.SIZE);
      if (storage != null && size >= 0 && !c.isNull(size))
        JobStorage.budget(storage.getUsableSpace(), c.getLong(size));
      String n = c.getString(c.getColumnIndexOrThrow(OpenableColumns.DISPLAY_NAME));
      if (n == null || n.trim().isEmpty() || n.equals(".") || n.equals("..") || n.contains("/")
          || n.contains("\\") || n.indexOf(0) >= 0)
        throw new IOException("Unsupported file name");
      return n;
    }
  }
  private File stage(Uri uri, File dir, AtomicBoolean token) throws IOException {
    JobStorage.check(token);
    File f = new File(dir, name(uri, dir));
    if (!f.createNewFile())
      throw new IOException("Duplicate file name. Rename one source and retry.");
    try (InputStream stream = getContentResolver().openInputStream(uri);
         OutputStream out = new FileOutputStream(f)) {
      JobStorage.copy(stream, out, token, dir::getUsableSpace);
    }
    return f;
  }
  private void writeDocument(File file, Uri uri, AtomicBoolean token) throws IOException {
    JobStorage.check(token);
    try (InputStream in = new FileInputStream(file);
         AssetFileDescriptor doc = getContentResolver().openAssetFileDescriptor(uri, "wt")) {
      if (doc == null)
        throw new IOException("Provider unavailable");
      try (FileOutputStream out = doc.createOutputStream()) {
        // A cached read can still match when the backing volume has already
        // run out of space. Ask the filesystem to finish writes before success.
        FileDescriptor fd = out.getFD();
        boolean regular = OsConstants.S_ISREG(Os.fstat(fd).st_mode);
        JobStorage.export(in, out, token, regular ? fd::sync : null);
      }
    } catch (ErrnoException e) {
      throw new IOException("Cannot inspect the destination", e);
    }
  }
  private void export(File dir, Uri parent, AtomicBoolean token) throws IOException {
    // Handle deeply nested archives without recursing on the Android worker stack.
    Deque<android.util.Pair<File, Uri>> folders = new ArrayDeque<>();
    folders.push(android.util.Pair.create(dir, parent));
    ContentResolver resolver = getContentResolver();
    while (!folders.isEmpty()) {
      android.util.Pair<File, Uri> next = folders.pop();
      File[] files = next.first.listFiles();
      if (files == null)
        throw new IOException("Cannot read extracted folder");
      for (File f : files) {
        JobStorage.check(token);
        if (java.nio.file.Files.isSymbolicLink(f.toPath()))
          throw new IOException("Links are unsupported");
        boolean folder = f.isDirectory();
        if (!folder && !f.isFile())
          throw new IOException("Only regular files can be extracted");
        Uri out = DocumentsContract.createDocument(resolver, next.second,
            folder ? DocumentsContract.Document.MIME_TYPE_DIR : "application/octet-stream",
            f.getName());
        if (out == null)
          throw new IOException("Destination refused " + f.getName());
        if (folder)
          folders.push(android.util.Pair.create(f, out));
        else
          writeDocument(f, out, token);
      }
    }
  }
  private void requestCancel() {
    if (active != null && active.compareAndSet(false, true)) {
      cancel.setEnabled(false);
      status.setText("Cancelling…");
      cancelNative(active);
    }
  }
  private void setBusy(boolean on) {
    busy = on;
    cancel.setVisibility(on ? View.VISIBLE : View.GONE);
    cancel.setEnabled(on);
    if (!on)
      active = null;
    progress.setVisibility(on ? View.VISIBLE : View.GONE);
    for (View v : actions) {
      v.setEnabled(!on);
      v.setAlpha(on ? .55f : 1f);
    }
  }
  private void work(String op, Uri dest) {
    final AtomicBoolean token = new AtomicBoolean();
    active = token;
    setBusy(true);
    scroll.smoothScrollTo(0, 0);
    status.setText(op.equals("create") ? "Creating and checking archive…"
            : op.equals("list")        ? "Reading archive…"
            : op.equals("test")        ? "Testing archive…"
                                       : "Extracting files…");
    final List<Uri> sources = new ArrayList<>(selection);
    selection.clear();
    executor.execute(() -> {
      File temp = null;
      boolean outputStarted = false;
      try {
        JobStorage.check(token);
        JobStorage.budget(getCacheDir().getUsableSpace(), 0);
        temp = java.nio.file.Files.createTempDirectory(getCacheDir().toPath(), "qf-job").toFile();
        File input = new File(temp, "input");
        if (!input.mkdir())
          throw new IOException("Storage unavailable");
        String result;
        if (op.equals("create")) {
          if (!name(dest, null).toLowerCase(Locale.ROOT).endsWith("." + extension))
            throw new IOException("Keep the ." + extension + " extension");
          for (Uri uri : sources) {
            if (uri.equals(dest))
              throw new IOException("Choose a new destination");
            stage(uri, input, token);
          }
          File archive = new File(temp, "data." + extension);
          JobStorage.check(token);
          result = runNative(op, input.getPath(), archive.getPath(), token,
              JobStorage.budget(temp.getUsableSpace(), 0));
          writeDocument(archive, dest, token);
        } else {
          File archive = stage(current, input, token);
          File out = new File(temp, "restored");
          JobStorage.check(token);
          result = runNative(op, archive.getPath(), out.getPath(), token,
              JobStorage.budget(temp.getUsableSpace(), 0));
          JobStorage.check(token);
          if (op.equals("extract")) {
            Uri root = DocumentsContract.buildDocumentUriUsingTree(
                dest, DocumentsContract.getTreeDocumentId(dest));
            outputStarted = true;
            Uri folder = DocumentsContract.createDocument(getContentResolver(), root,
                DocumentsContract.Document.MIME_TYPE_DIR, archive.getName() + " extracted");
            if (folder == null)
              throw new IOException("Cannot create destination folder");
            export(out, folder, token);
          }
          if (op.equals("list"))
            runOnUiThread(() -> {
              archiveTitle.setText(archive.getName());
              details.setText(result);
              archiveTools.setVisibility(View.VISIBLE);
            });
        }
        runOnUiThread(() -> {
          setBusy(false);
          status.setText(op.equals("list") ? "Archive opened" : result);
        });
      } catch (Exception e) {
        String warning = outputStarted || op.equals("create")
            ? " The destination may be incomplete. Keep your originals."
            : "";
        String reason = e.getMessage() == null ? "Operation failed" : e.getMessage();
        runOnUiThread(() -> {
          setBusy(false);
          status.setText((token.get() ? "Cancelled." : "Stopped · " + reason) + warning);
        });
      } finally {
        if (temp != null) {
          try {
            JobStorage.clean(temp);
          } catch (IOException e) {
            runOnUiThread(() -> {
              if (!busy)
                status.append(" Temporary files remain. Restart the app to retry cleanup.");
            });
          }
        }
      }
    });
  }
  @Override
  protected void onDestroy() {
    requestCancel();
    super.onDestroy();
  }
}
