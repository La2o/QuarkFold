package io.github.la2o.quarkfold;

import java.io.*;
import java.nio.file.*;
import java.util.Random;
import java.util.concurrent.*;
import java.util.concurrent.atomic.AtomicBoolean;

// Minimal JNI caller for Linux host tests. This source is never packaged.
public final class MainActivity {
  static native String runNative(String op, String input, String output,
      AtomicBoolean token, long available) throws IOException;
  static native void cancelNative(AtomicBoolean token);

  private static void require(boolean ok) {
    if (!ok)
      throw new AssertionError();
  }

  private static void streamChecks() throws IOException {
    byte[] data = new byte[(1 << 20) + 1];
    ByteArrayOutputStream output = new ByteArrayOutputStream();
    AtomicBoolean token = new AtomicBoolean();
    try {
      JobStorage.copy(new ByteArrayInputStream(data), output, token,
          () -> JobStorage.RESERVE + (1 << 20) - output.size());
      throw new AssertionError("continued writing past free space");
    } catch (IOException e) {
      require(e.getMessage().contains("Low device storage") && output.size() == (1 << 20));
    }
    require(JobStorage.budget(Long.MAX_VALUE, 0) == Long.MAX_VALUE - JobStorage.RESERVE);
    try {
      JobStorage.budget(Long.MAX_VALUE, Long.MAX_VALUE);
      throw new AssertionError("accepted an oversized document");
    } catch (IOException expected) {
      require(expected.getMessage().contains("Low device storage"));
    }
    output.reset();
    try {
      JobStorage.copy(new ByteArrayInputStream(data) {
        @Override
        public int read(byte[] b, int offset, int length) {
          token.set(true);
          return super.read(b, offset, length);
        }
      }, output, token, null);
      throw new AssertionError("discarded a cancellation during a read");
    } catch (InterruptedIOException expected) {
      require(output.size() == 0);
    }
    JobStorage.copy(new ByteArrayInputStream(data), output, new AtomicBoolean(), null);
    require(output.size() == data.length);
  }

  private static void exportChecks() throws IOException {
    byte[] data = new byte[(1 << 20) + 3];
    ByteArrayOutputStream output = new ByteArrayOutputStream();
    AtomicBoolean token = new AtomicBoolean();
    SyncFailedException full = new SyncFailedException("full");
    try {
      JobStorage.export(new ByteArrayInputStream(data), output, token, () -> {
        require(output.size() == data.length);
        throw full;
      });
      throw new AssertionError("false success after delayed write failure");
    } catch (IOException e) {
      require(e.getCause() == full && e.getMessage().contains("destination space"));
    }
    output.reset();
    AtomicBoolean synced = new AtomicBoolean();
    JobStorage.export(new ByteArrayInputStream(data), output, token, () -> synced.set(true));
    require(synced.get() && output.size() == data.length);
    // Provider pipes cannot use FileDescriptor.sync().
    output.reset();
    JobStorage.export(new ByteArrayInputStream(data), output, token, null);
    require(output.size() == data.length);
  }

  private static void recoverChecks(Path cache) throws IOException {
    Path keep = Files.createDirectory(cache.resolve("job-backup"));
    Path original = Files.createFile(keep.resolve("original"));
    Path alias = Files.createSymbolicLink(cache.resolve("qf-job123"), keep);
    Path legacy = Files.createTempDirectory(cache, "job");
    Path current = Files.createTempDirectory(cache, "qf-job");
    Files.createSymbolicLink(legacy.resolve("link"), keep);
    Files.createFile(Files.createDirectory(current.resolve("input")).resolve("partial"));
    require(JobStorage.recover(cache.toFile()));
    require(Files.exists(original) && Files.isSymbolicLink(alias));
    require(!Files.exists(current) && !Files.exists(legacy));
    require(!JobStorage.recover(cache.toFile()));
  }

  private static void nativeChecks(Path dir) throws Exception {
    Path source = Files.createDirectory(dir.resolve("input"));
    Path file = source.resolve("file");
    Path archive = dir.resolve("test.zip");
    byte[] random = new byte[8 << 20];
    new Random(42).nextBytes(random);
    Files.write(file, random);
    AtomicBoolean token = new AtomicBoolean();
    AtomicBoolean stale = new AtomicBoolean(true);
    try {
      runNative("create", source.toString(), archive.toString(), stale, Long.MAX_VALUE);
      throw new AssertionError("discarded a cancellation before JNI registration");
    } catch (IOException expected) {
      require(expected.getMessage().contains("Cancelled"));
    }
    ExecutorService worker = Executors.newSingleThreadExecutor();
    try {
      Future<String> job = worker.submit(() ->
          runNative("create", source.toString(), archive.toString(), token, Long.MAX_VALUE));
      // Leave token false so only cancellation of the registered engine can stop it.
      long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(30);
      while (!job.isDone() && System.nanoTime() < deadline) {
        cancelNative(token);
        Thread.sleep(1);
      }
      try {
        job.get(1, TimeUnit.SECONDS);
        throw new AssertionError("native cancellation missed");
      } catch (ExecutionException expected) {
        require(expected.getCause() instanceof IOException
            && expected.getCause().getMessage().contains("Cancelled"));
      }
      require(!Files.exists(archive) && Files.size(file) == random.length);
      Future<String> retry = worker.submit(() -> runNative("create", source.toString(),
          archive.toString(), new AtomicBoolean(), Long.MAX_VALUE));
      while (!retry.isDone() && System.nanoTime() < deadline) {
        cancelNative(token);
        Thread.sleep(1);
      }
      require(retry.get(1, TimeUnit.SECONDS).startsWith("Created and tested"));
    } finally {
      worker.shutdownNow();
    }
  }

  public static void main(String[] args) throws Exception {
    System.loadLibrary("quarkfold_android");
    Path root = Paths.get(args[0]);
    streamChecks();
    exportChecks();
    recoverChecks(Files.createDirectory(root.resolve("cache")));
    nativeChecks(root);
    System.out.println("Storage, recovery, JNI cancellation and retry checks passed");
  }
}
