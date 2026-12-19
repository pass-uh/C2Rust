/* AFL++ harness for GNU head: one input -> one run of head's own main. */
#include <config.h>
#include <dirent.h>
#include <fcntl.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <time.h>
#include <unistd.h>
#undef open
#undef openat
#undef close
#undef read
#undef write
#undef dup2
#undef pipe
#undef fork
#undef mkdir
#undef chdir
#undef chmod
#undef fchmodat
#undef unlinkat
#undef fdopendir
#undef readdir
#undef closedir
#undef getenv
#undef setenv
#undef clearenv
#undef getppid
#undef malloc
#undef realloc
#undef free
#undef snprintf
#undef nanosleep
#undef strstr
#undef strlen
#undef strcmp
#undef memcpy
#undef pthread_create

int __real_main (int argc, char **argv);

static unsigned char *in;
static size_t inlen, pos;
static char *keep, *av[49];

static unsigned long long num (int n)
{
  unsigned long long v = 0;
  for (int i = 0; i < n; i++)
    if (pos < inlen)
      v |= (unsigned long long) in[pos++] << (8 * i);
  return v;
}

static const unsigned char *bytes (unsigned long long len, size_t *n)
{
  size_t r = inlen - pos;
  if (len < r)
    r = (size_t) len;
  const unsigned char *p = in + pos;
  pos += r;
  *n = r;
  return p;
}

static char *cstr (const unsigned char *p, size_t n)
{
  char *s = malloc (n + 1);
  memcpy (s, p, n);
  s[n] = 0;
  return s;
}

static char *cat (const char *a, const char *b)
{
  size_t x = strlen (a), y = strlen (b);
  char *s = malloc (x + y + 1);
  memcpy (s, a, x);
  memcpy (s + x, b, y + 1);
  return s;
}

static void wr (int fd, const unsigned char *p, size_t n)
{
  while (n > 0)
    {
      ssize_t r = write (fd, p, n);
      if (r <= 0)
        break;
      p += r;
      n -= r;
    }
}

static void put (int fd, int t)
{
  if (fd >= 0 && fd != t)
    {
      dup2 (fd, t);
      close (fd);
    }
}

static int dotdot (const char *p)
{
  for (const char *s = p; (s = strstr (s, "..")); s++)
    if ((s == p || s[-1] == '/') && (s[2] == 0 || s[2] == '/'))
      return 1;
  return 0;
}

/* Remove NM under directory fd D, recursively, inside this process. */
static void rm_at (int d, const char *nm)
{
  if (unlinkat (d, nm, 0) == 0 || unlinkat (d, nm, AT_REMOVEDIR) == 0)
    return;
  fchmodat (d, nm, 0700, 0);
  int fd = openat (d, nm, O_RDONLY | O_CLOEXEC);
  if (fd < 0)
    return;
  DIR *dir = fdopendir (fd);
  if (!dir)
    {
      close (fd);
      return;
    }
  struct dirent *e;
  while ((e = readdir (dir)))
    if (strcmp (e->d_name, ".") && strcmp (e->d_name, ".."))
      rm_at (fd, e->d_name);
  closedir (dir);
  unlinkat (d, nm, AT_REMOVEDIR);
}

static void *watch (void *a)
{
  struct timespec t = { 0, 900000000 };
  (void) a;
  nanosleep (&t, NULL);
  _exit (0);
}

int __wrap_main (int argc, char **argv)
{
  (void) argc;
  (void) argv;
  size_t cap = 1 << 16;
  in = malloc (cap);
  while (in)
    {
      if (inlen == cap)
        {
          unsigned char *t = realloc (in, cap * 2);
          if (!t)
            break;
          in = t;
          cap *= 2;
        }
      ssize_t r = read (0, in + inlen, cap - inlen);
      if (r <= 0)
        break;
      inlen += r;
    }

  char *cw = getenv ("CQ_WORK"), pid[32];
  if (!cw)
    {
      snprintf (pid, sizeof pid, "/tmp/cqh.%ld", (long) getppid ());
      cw = pid;
    }
  char *w = cat (cw, ""), *win = cat (cw, ".in"), *wout = cat (cw, ".out");
  char *path = getenv ("PATH");
  path = path ? cat (path, "") : NULL;
  rm_at (AT_FDCWD, w);
  rm_at (AT_FDCWD, win);
  rm_at (AT_FDCWD, wout);
  int od = open (".", O_PATH | O_CLOEXEC);
  if (mkdir (w, 0700) != 0 || chdir (w) != 0)
    {
      free (w); free (win); free (wout); free (path); free (in);
      if (od >= 0)
        close (od);
      return 0;
    }

  int ik = num (1) % 4;
  int ok = num (1) % 6;
  int oi = num (1);
  int oa = num (1) != 0;
  unsigned long long L = num (8);
  size_t sl;
  const unsigned char *sd = bytes (L, &sl);
  int ne = num (1);
  char *en[256], *ev[256];
  for (int i = 0; i < ne; i++)
    {
      size_t l;
      const unsigned char *p = bytes (num (2), &l);
      en[i] = cstr (p, l);
      p = bytes (num (2), &l);
      ev[i] = cstr (p, l);
    }
  int na = num (1);
  const unsigned char *ap[256];
  size_t al[256];
  for (int i = 0; i < na; i++)
    ap[i] = bytes (num (2), &al[i]);
  if (na > 47)
    na = 47;
  int nf = num (1), fk[256], fm[256], made[256];
  char *fp[256];
  const unsigned char *fd_[256];
  size_t fl[256];
  for (int i = 0; i < nf; i++)
    {
      size_t l;
      const unsigned char *p = bytes (num (2), &l);
      fp[i] = cstr (p, l);
      fk[i] = num (1);
      fm[i] = num (2);
      fd_[i] = bytes (num (8), &fl[i]);
    }

  for (int i = 0; i < nf; i++)
    {
      made[i] = 0;
      if (fp[i][0] == '/' || dotdot (fp[i]))
        continue;
      if (fk[i] == 1)
        made[i] = mkdir (fp[i], 0700) == 0;
      else
        {
          int f = open (fp[i], O_WRONLY | O_CREAT | O_EXCL | O_CLOEXEC, 0600);
          if (f >= 0)
            {
              made[i] = 1;
              wr (f, fd_[i], fl[i]);
              close (f);
            }
        }
    }

  if (ik == 0)
    put (open ("/dev/null", O_RDONLY), 0);
  else if (ik == 1)
    {
      int f = openat (od, win, O_WRONLY | O_CREAT | O_TRUNC | O_CLOEXEC, 0600);
      if (f >= 0)
        {
          wr (f, sd, sl);
          close (f);
        }
      put (openat (od, win, O_RDONLY), 0);
    }
  else if (ik == 2)
    {
      int p[2];
      if (pipe (p) == 0)
        {
          if (fork () == 0)
            {
              close (p[0]);
              close (1);
              wr (p[1], sd, sl);
              _exit (0);
            }
          close (p[1]);
          put (p[0], 0);
        }
    }
  else
    close (0);

  int af = oa ? O_APPEND : 0;
  if (ok == 0)
    put (openat (od, wout, O_WRONLY | O_CREAT | O_TRUNC | af, 0644), 1);
  else if (ok == 1)
    put (open ("/dev/null", O_WRONLY), 1);
  else if (ok == 2)
    put (open ("/dev/full", O_WRONLY), 1);
  else if (ok == 4)
    close (1);
  else if (ok == 5 && oi < nf)
    put (open (fp[oi], O_WRONLY | af), 1);

  for (int i = nf - 1; i >= 0; i--)
    if (made[i])
      chmod (fp[i], fm[i] & 07777);
  if (od >= 0)
    close (od);

  clearenv ();
  if (path)
    setenv ("PATH", path, 1);
  for (int i = 0; i < ne; i++)
    {
      setenv (en[i], ev[i], 1);
      free (en[i]);
      free (ev[i]);
    }

  size_t tot = 5, o = 5;
  for (int i = 0; i < na; i++)
    tot += al[i] + 1;
  keep = malloc (tot);
  memcpy (keep, "head", 5);
  av[0] = keep;
  for (int i = 0; i < na; i++)
    {
      memcpy (keep + o, ap[i], al[i]);
      keep[o + al[i]] = 0;
      av[i + 1] = keep + o;
      o += al[i] + 1;
    }
  av[na + 1] = NULL;

  for (int i = 0; i < nf; i++)
    free (fp[i]);
  free (w); free (win); free (wout); free (path); free (in);
  in = NULL;

  pthread_t t;
  pthread_create (&t, NULL, watch, NULL);
  return __real_main (na + 1, av);
}
