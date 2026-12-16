package io.github.la2o.quarkfold;

import java.io.*;
import java.nio.file.*;
import java.nio.file.attribute.BasicFileAttributes;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.function.LongSupplier;

final class JobStorage {
  static final long RESERVE = 16L << 20;
  private static final int BUFFER = 128 << 10;

  static void check(AtomicBoolean cancelled) throws IOException {
    if (cancelled.get())
      throw new InterruptedIOException("Cancelled");
  }

  static long budget(long free, long needed) throws IOException {
    if (free <= RESERVE || needed > free - RESERVE)
      throw new IOException("Low device storage. Free up space and retry.");
    return free - RESERVE;
  }

  static void copy(InputStream in, OutputStream out, AtomicBoolean cancelled,
      LongSupplier free) throws IOException {
    if (in == null || out == null)
      throw new IOException("Provider unavailable");
    byte[] buf = new byte[BUFFER];
    long checked = 0;
    while (true) {
      check(cancelled);
      int n = in.read(buf);
      if (n < 0)
        return;
      check(cancelled);
      // Unknown sizes and remote documents must be checked as they arrive.
      if (free != null && checked < n)
        checked = Math.min(1L << 20, budget(free.getAsLong(), n));
      out.write(buf, 0, n);
      checked -= n;
    }
  }

  interface Sync {
    void finish() throws IOException;
  }

  static void export(InputStream in, OutputStream out, AtomicBoolean cancelled,
      Sync sync) throws IOException {
    copy(in, out, cancelled, null);
    out.flush();
    // Pipes have no disk to sync. Their provider handles final persistence.
    if (sync != null) {
      try {
        sync.finish();
      } catch (IOException failure) {
        throw new IOException("Cannot finish writing. Check destination space.", failure);
      }
    }
  }

  // Run only on the process-wide job executor. Stages from preview 1 used
  // createTempDirectory(cache, "job"). Never traverse links or provider URIs.
  static boolean recover(File cache) throws IOException {
    File[] old = cache.listFiles(f -> f.getName().matches("(qf-)?job[0-9]+"));
    if (old == null)
      throw new IOException("Cannot inspect temporary storage");
    boolean found = false;
    for (File dir : old) {
      if (Files.isDirectory(dir.toPath(), LinkOption.NOFOLLOW_LINKS)) {
        clean(dir);
        found = true;
      }
    }
    return found;
  }

  static void clean(File dir) throws IOException {
    Files.walkFileTree(dir.toPath(), new SimpleFileVisitor<Path>() {
      @Override
      public FileVisitResult visitFile(Path file, BasicFileAttributes attrs) throws IOException {
        Files.deleteIfExists(file);
        return FileVisitResult.CONTINUE;
      }
      @Override
      public FileVisitResult postVisitDirectory(Path path, IOException failure) throws IOException {
        if (failure != null)
          throw failure;
        Files.deleteIfExists(path);
        return FileVisitResult.CONTINUE;
      }
    });
  }
}
