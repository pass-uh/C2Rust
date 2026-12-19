#include <config.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <fcntl.h>
#include <dirent.h>
#include <pthread.h>
#include <time.h>
#include <sys/types.h>
#include <sys/stat.h>
#undef open
#undef close
#undef read
#undef write
#undef dup2
#undef pipe
#undef fcntl
#undef chdir
#undef mkdir
#undef rmdir
#undef unlink
#undef chmod
#undef mkfifo
#undef lstat
#undef fstat
#undef opendir
#undef readdir
#undef closedir
#undef malloc
#undef realloc
#undef free
#undef setenv
#undef unsetenv
#undef getenv
#undef snprintf
#undef nanosleep
#undef getppid
#undef strchr

extern char **environ;
int __real_main (int, char **);

static unsigned char *in;
static size_t inlen, pos;
static char *args[49];

static size_t rd8 (void) { return pos < inlen ? in[pos++] : 0; }
static size_t rd16 (void) { size_t a = rd8 (); return a | rd8 () << 8; }
static size_t rd32 (void) { size_t a = rd16 (); return a | rd16 () << 16; }
static unsigned char *rdb (size_t n, size_t *got)
{
  if (n > inlen - pos) n = inlen - pos;
  *got = n; pos += n;
  return in + pos - n;
}

/* Copy N bytes to a C string; with W, each byte 1 becomes W.  */
static char *dupn (const unsigned char *p, size_t n, const char *w)
{
  size_t wl = w ? strlen (w) : 0, m = 0, i, j = 0;
  for (i = 0; i < n; i++) m += (w && p[i] == 1) ? wl : 1;
  char *s = malloc (m + 1);
  if (!s) abort ();
  for (i = 0; i < n; i++)
    if (w && p[i] == 1) { memcpy (s + j, w, wl); j += wl; }
    else s[j++] = p[i];
  s[j] = 0;
  return s;
}

static void rmr (const char *p)
{
  struct stat st;
  if (lstat (p, &st)) return;
  if (S_ISDIR (st.st_mode))
    {
      chmod (p, 0700);
      DIR *d = opendir (p);
      if (d)
        {
          struct dirent *e;
          size_t pl = strlen (p);
          while ((e = readdir (d)))
            {
              if (!strcmp (e->d_name, ".") || !strcmp (e->d_name, "..")) continue;
              size_t el = strlen (e->d_name);
              char *c = malloc (pl + el + 2);
              if (!c) abort ();
              memcpy (c, p, pl); c[pl] = '/'; memcpy (c + pl + 1, e->d_name, el + 1);
              rmr (c);
              free (c);
            }
          closedir (d);
        }
      rmdir (p);
    }
  else
    unlink (p);
}

static void wall (int fd, const unsigned char *d, size_t n)
{
  while (n)
    {
      ssize_t k = write (fd, d, n);
      if (k <= 0) break;
      d += k; n -= k;
    }
}
static void mv (int fd, int t) { if (fd != t) { dup2 (fd, t); close (fd); } }
static void blk (int fd) { int f = fcntl (fd, F_GETFL); if (f >= 0) fcntl (fd, F_SETFL, f & ~O_NONBLOCK); }

/* A path not made: empty, absolute, holding "..", or naming the folder itself.  */
static int bad (const char *p)
{
  if (!*p || *p == '/') return 1;
  int real = 0;
  const char *s = p;
  while (*s)
    {
      const char *e = strchr (s, '/');
      size_t l = e ? (size_t) (e - s) : strlen (s);
      if (l == 2 && s[0] == '.' && s[1] == '.') return 1;
      if (l && !(l == 1 && s[0] == '.')) real = 1;
      s += l;
      if (*s) s++;
    }
  return !real;
}
static void mkparents (char *p)
{
  for (char *s = p + 1; *s; s++)
    if (*s == '/') { *s = 0; mkdir (p, 0755); *s = '/'; }
}
static void *killer (void *a)
{
  struct timespec t = { 0, 900000000 };
  nanosleep (&t, NULL);
  _exit (0);
  return a;
}

int
__wrap_main (int argc, char **argv)
{
  size_t cap = 0, i, l, g;
  (void) argc; (void) argv;
  for (;;)
    {
      if (inlen == cap)
        {
          cap = cap ? 2 * cap : 65536;
          in = realloc (in, cap);
          if (!in) abort ();
        }
      ssize_t k = read (0, in + inlen, cap - inlen);
      if (k <= 0) break;
      inlen += k;
    }
  const char *cq = getenv ("CQ_WORK");
  char *w = malloc (cq ? strlen (cq) + 1 : 32);
  if (!w) abort ();
  if (cq) strcpy (w, cq); else snprintf (w, 32, "/tmp/cqh.%d", (int) getppid ());
  size_t wl = strlen (w);
  char *win = malloc (wl + 4), *wout = malloc (wl + 5);
  if (!win || !wout) abort ();
  memcpy (win, w, wl); memcpy (win + wl, ".in", 4);
  memcpy (wout, w, wl); memcpy (wout + wl, ".out", 5);
  rmr (w); rmr (win); rmr (wout);
  if (mkdir (w, 0755) || chdir (w))
    {
      free (in); free (w); free (win); free (wout);
      exit (0);
    }
  size_t sin = rd8 () % 4, sout = rd8 () % 7, sidx = rd8 (), na = rd8 (), ne = rd8 (), nf = rd8 ();

  int n = 0;
  args[0] = (char *) "tail";
  for (i = 0; i < na; i++)
    {
      l = rd16 ();
      unsigned char *p = rdb (l, &g);
      if (n < 47) args[++n] = dupn (p, g, w);
    }
  args[n + 1] = NULL;

  size_t nv = 0;
  while (environ[nv]) nv++;
  char **names = malloc ((nv + 1) * sizeof *names);
  if (!names) abort ();
  for (i = 0; i < nv; i++)
    {
      const char *e = strchr (environ[i], '=');
      names[i] = dupn ((const unsigned char *) environ[i],
                       e ? (size_t) (e - environ[i]) : strlen (environ[i]), NULL);
    }
  for (i = 0; i < nv; i++)
    {
      if (strcmp (names[i], "PATH")) unsetenv (names[i]);
      free (names[i]);
    }
  free (names);
  for (i = 0; i < ne; i++)
    {
      l = rd16 ();
      unsigned char *p = rdb (l, &g);
      char *s = dupn (p, g, w), *eq = strchr (s, '=');
      if (eq) *eq++ = 0; else eq = s + strlen (s);
      setenv (s, eq, 1);
      free (s);
    }

  char *fp[256]; int fok[256]; unsigned fm[256];
  for (i = 0; i < nf; i++)
    {
      l = rd16 ();
      unsigned char *p = rdb (l, &g);
      fp[i] = dupn (p, g, NULL);
      size_t kind = rd8 () % 3;
      fm[i] = rd16 () & 07777;
      l = rd32 ();
      unsigned char *d = rdb (l, &g);
      fok[i] = !bad (fp[i]);
      if (!fok[i]) continue;
      mkparents (fp[i]);
      if (kind == 0)
        {
          int fd = open (fp[i], O_WRONLY | O_CREAT | O_TRUNC | O_NONBLOCK, 0600);
          if (fd >= 0) { wall (fd, d, g); close (fd); }
        }
      else if (kind == 1) mkdir (fp[i], 0700);
      else mkfifo (fp[i], 0600);
    }
  for (i = 0; i < nf; i++) if (fok[i]) chmod (fp[i], fm[i]);
  unsigned char *sd = rdb (inlen - pos, &g);
  size_t sdl = g;

  if ((sout == 5 || sout == 6) && (!nf || !fok[sidx % nf])) sout = 0;
  int fd = -1, leave = 0, pp[2];
  struct stat st;
  switch (sout)
    {
    case 0: fd = open (wout, O_WRONLY | O_CREAT | O_TRUNC | O_NONBLOCK, 0644); break;
    case 1:
      if (fstat (1, &st) == 0 && S_ISFIFO (st.st_mode)) leave = 1;
      else if (pipe (pp) == 0) fd = pp[1];
      break;
    case 2: fd = open ("/dev/null", O_WRONLY | O_NONBLOCK); break;
    case 3: fd = open ("/dev/full", O_WRONLY | O_NONBLOCK); break;
    case 4: break;
    default: fd = open (fp[sidx % nf], O_WRONLY | O_NONBLOCK | (sout == 6 ? O_APPEND : 0));
    }
  if (!leave) { if (fd < 0) close (1); else { blk (fd); mv (fd, 1); } }

  fd = -1;
  if (sin == 0)
    {
      if (pipe (pp) == 0)
        {
          wall (pp[1], sd, sdl < 65536 ? sdl : 65536);
          close (pp[1]);
          fd = pp[0];
        }
    }
  else if (sin == 1)
    {
      int f = open (win, O_WRONLY | O_CREAT | O_TRUNC, 0644);
      if (f >= 0) { wall (f, sd, sdl); close (f); }
      fd = open (win, O_RDONLY);
    }
  else if (sin == 2)
    fd = open ("/dev/null", O_RDONLY);
  if (fd < 0) close (0); else mv (fd, 0);

  for (i = 0; i < nf; i++) free (fp[i]);
  free (in); in = NULL;
  free (w); free (win); free (wout);
  pthread_t th;
  if (pthread_create (&th, NULL, killer, NULL) == 0) pthread_detach (th);
  return __real_main (n + 1, args);
}
