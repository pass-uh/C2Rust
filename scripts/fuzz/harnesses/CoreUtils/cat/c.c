#include <config.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <fcntl.h>
#include <dirent.h>
#include <errno.h>
#include <pthread.h>
#include <time.h>
#include <sys/stat.h>
#undef open
#undef openat
#undef close
#undef read
#undef write
#undef mkdir
#undef chdir
#undef chmod
#undef fchmod
#undef unlinkat
#undef fdopendir
#undef readdir
#undef rewinddir
#undef closedir
#undef dirfd
#undef dup2
#undef pipe
#undef fork
#undef getenv
#undef setenv
#undef clearenv
#undef malloc
#undef realloc
#undef getppid
#undef nanosleep
#undef pthread_create
#undef snprintf
#undef strlen
#undef strchr
#undef strcmp
#undef memcpy
#undef abort
#undef _exit

int __real_main (int, char **);

struct f { char *path; unsigned mode; int dir, made; char *data; size_t len; };
static unsigned char *in;
static size_t inlen, pos;
static char name[] = "cat", *args[50], *env[512], *w, *wi, *wo, *path;
static struct f fs[256];

static unsigned long long num (int n)
{
  unsigned long long v = 0;
  for (int i = 0; i < n; i++)
    if (pos < inlen)
      v |= (unsigned long long) in[pos++] << (8 * i);
  return v;
}

static char *str (int n, size_t *len)
{
  size_t l = num (n);
  if (l > inlen - pos)
    l = inlen - pos;
  char *s = malloc (l + 1);
  if (!s)
    abort ();
  memcpy (s, in + pos, l);
  s[l] = 0;
  pos += l;
  if (len)
    *len = l;
  return s;
}

static char *cat2 (const char *a, const char *b)
{
  size_t x = strlen (a), y = strlen (b);
  char *s = malloc (x + y + 1);
  if (!s)
    abort ();
  memcpy (s, a, x);
  memcpy (s + x, b, y + 1);
  return s;
}

static void wall (int fd, const void *d, size_t n)
{
  size_t o = 0;
  while (o < n)
    {
      ssize_t k = write (fd, (const char *) d + o, n - o);
      if (k <= 0)
        break;
      o += k;
    }
}

static int safe (const char *p)
{
  int real = 0;
  if (*p == '/')
    return 0;
  for (;;)
    {
      const char *e = strchr (p, '/');
      size_t l = e ? (size_t) (e - p) : strlen (p);
      if (l == 2 && p[0] == '.' && p[1] == '.')
        return 0;
      if (l && !(l == 1 && p[0] == '.'))
        real = 1;
      if (!e)
        return real;
      p = e + 1;
    }
}

static void mkparents (char *p)
{
  for (char *s = p + 1; *s; s++)
    if (*s == '/')
      {
        *s = 0;
        mkdir (p, 0755);
        *s = '/';
      }
}

static int rm_at (int dfd, const char *nm)
{
  if (unlinkat (dfd, nm, 0) == 0 || errno == ENOENT)
    return 0;
  int fd = openat (dfd, nm, O_RDONLY | O_DIRECTORY | O_NOFOLLOW);
  if (fd >= 0)
    {
      fchmod (fd, 0700);
      DIR *d = fdopendir (fd);
      if (!d)
        close (fd);
      else
        {
          int again = 1;
          while (again)
            {
              struct dirent *e;
              again = 0;
              rewinddir (d);
              while ((e = readdir (d)))
                if (strcmp (e->d_name, ".") && strcmp (e->d_name, "..")
                    && rm_at (dirfd (d), e->d_name) == 0)
                  again = 1;
            }
          closedir (d);
        }
    }
  return unlinkat (dfd, nm, AT_REMOVEDIR) == 0 ? 0 : -1;
}

static void *wd (void *a)
{
  struct timespec t = { 1, 0 };
  nanosleep (&t, NULL);
  _exit (0);
  return a;
}

int __wrap_main (int argc, char **argv)
{
  (void) argc;
  (void) argv;
  size_t cap = 65536;
  ssize_t r;
  in = malloc (cap);
  if (!in)
    abort ();
  while ((r = read (0, in + inlen, cap - inlen)) > 0)
    if ((inlen += r) == cap && !(in = realloc (in, cap *= 2)))
      abort ();
  int sk = num (1) % 4;
  int ko = num (1) % 6;
  int ofi = num (1);
  int oap = num (1) & 1;
  int na = num (1) % 49;
  args[0] = name;
  for (int i = 0; i < na; i++)
    args[i + 1] = str (2, NULL);
  args[na + 1] = NULL;
  int ne = num (1);
  for (int i = 0; i < 2 * ne; i++)
    env[i] = str (2, NULL);
  int nf = num (1);
  for (int i = 0; i < nf; i++)
    {
      fs[i].path = str (2, NULL);
      fs[i].mode = num (2) & 07777;
      fs[i].dir = num (1) & 1;
      fs[i].data = str (4, &fs[i].len);
      fs[i].made = 0;
    }
  const unsigned char *sd = in + pos;
  size_t sdl = inlen - pos;

  const char *cq = getenv ("CQ_WORK"), *pa = getenv ("PATH");
  char b[32];
  snprintf (b, sizeof b, "/tmp/cqh.%d", (int) getppid ());
  w = cat2 (cq ? cq : b, "");
  path = pa ? cat2 (pa, "") : NULL;
  wi = cat2 (w, ".in");
  wo = cat2 (w, ".out");
  rm_at (AT_FDCWD, w);
  rm_at (AT_FDCWD, wi);
  rm_at (AT_FDCWD, wo);
  if (mkdir (w, 0755) != 0)
    _exit (0);
  int sfd = -1, ofd = -2;
  if (sk == 2)
    {
      int fd = open (wi, O_WRONLY | O_CREAT | O_TRUNC, 0644);
      if (fd >= 0)
        {
          wall (fd, sd, sdl);
          close (fd);
        }
      sfd = open (wi, O_RDONLY);
    }
  if (ko == 0)
    ofd = open (wo, O_WRONLY | O_CREAT | O_TRUNC, 0644);
  if (chdir (w) != 0)
    _exit (0);
  for (int i = 0; i < nf; i++)
    {
      struct f *f = &fs[i];
      if (!safe (f->path))
        continue;
      mkparents (f->path);
      f->made = 1;
      if (f->dir)
        mkdir (f->path, 0700);
      else
        {
          int fd = open (f->path, O_WRONLY | O_CREAT | O_TRUNC, 0600);
          if (fd >= 0)
            {
              wall (fd, f->data, f->len);
              close (fd);
            }
        }
    }
  if (ko == 2)
    ofd = open ("/dev/null", O_WRONLY);
  if (ko == 3)
    ofd = open ("/dev/full", O_WRONLY);
  if (ko == 4)
    ofd = -1;
  if (ko == 5)
    {
      struct f *o = nf ? &fs[ofi % nf] : NULL;
      ofd = o && o->made && !o->dir
            ? open (o->path, O_WRONLY | (oap ? O_APPEND : 0)) : -1;
      if (ofd < 0)
        ofd = open ("/dev/null", O_WRONLY);
    }
  for (int i = nf - 1; i >= 0; i--)
    if (fs[i].made)
      chmod (fs[i].path, fs[i].mode);
  clearenv ();
  if (path)
    setenv ("PATH", path, 1);
  for (int i = 0; i < ne; i++)
    setenv (env[2 * i], env[2 * i + 1], 1);
  if (sk == 0)
    sfd = open ("/dev/null", O_RDONLY);
  if (sk == 1)
    {
      int p[2];
      if (pipe (p) == 0)
        {
          if (fork () == 0)
            {
              close (p[0]);
              close (1);
              wall (p[1], sd, sdl);
              _exit (0);
            }
          close (p[1]);
          sfd = p[0];
        }
    }
  if (sfd >= 0)
    {
      if (sfd != 0)
        {
          dup2 (sfd, 0);
          close (sfd);
        }
    }
  else
    close (0);
  if (ofd >= 0)
    {
      if (ofd != 1)
        {
          dup2 (ofd, 1);
          close (ofd);
        }
    }
  else if (ofd == -1)
    close (1);
  pthread_t t;
  pthread_create (&t, NULL, wd, NULL);
  return __real_main (na + 1, args);
}
