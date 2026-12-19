#include <config.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <errno.h>
#include <fcntl.h>
#include <unistd.h>
#include <dirent.h>
#include <sys/stat.h>
#undef open
#undef close
#undef read
#undef write
#undef dup2
#undef pipe
#undef mkdir
#undef rmdir
#undef chdir
#undef chmod
#undef unlink
#undef mkfifo
#undef setenv
#undef unsetenv
#undef getenv
#undef getcwd
#undef opendir
#undef readdir
#undef closedir
#undef malloc
#undef realloc
#undef free
#undef strdup
#undef strndup
#undef snprintf
#undef exit

/* Input: u8 stdin kind, u8 stdout kind, u8 stdout file, u8 append, u32le n + n stdin bytes,
   then records until end: u8 kind, u16le mode, u16le n + n name bytes, u32le m + m data bytes. */

extern char **environ;
int __real_main (int, char **);

#define MAX_ARGS 48
#define PIPE_MAX 65536

static unsigned char *in;
static size_t len, pos;
static char **g_args;
struct fent { char *path; unsigned mode; int made; };

static unsigned long long num (int n)
{
  unsigned long long v = 0;
  for (int k = 0; k < n; k++)
    if (pos < len)
      v |= (unsigned long long) in[pos++] << (8 * k);
  return v;
}

static size_t take (unsigned long long n, unsigned char **p)
{
  size_t a = len - pos < n ? len - pos : (size_t) n;
  *p = in + pos;
  pos += a;
  return a;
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
  char *s = malloc (strlen (a) + strlen (b) + 1);
  strcpy (s, a);
  strcat (s, b);
  return s;
}

static void wr (int fd, const unsigned char *p, size_t n)
{
  while (n)
    {
      ssize_t r = write (fd, p, n);
      if (r <= 0)
        break;
      p += r;
      n -= r;
    }
}

static void rmtree (const char *p)
{
  if (unlink (p) == 0 || errno == ENOENT)
    return;
  chmod (p, 0700);
  DIR *d = opendir (p);
  if (d)
    {
      struct dirent *e;
      while ((e = readdir (d)))
        {
          if (!strcmp (e->d_name, ".") || !strcmp (e->d_name, ".."))
            continue;
          char *t = cat (p, "/"), *c = cat (t, e->d_name);
          free (t);
          rmtree (c);
          free (c);
        }
      closedir (d);
    }
  rmdir (p);
}

static int safe (const char *p)
{
  if (*p == '/')
    return 0;
  int real = 0;
  for (const char *s = p;;)
    {
      const char *e = strchr (s, '/');
      size_t n = e ? (size_t) (e - s) : strlen (s);
      if (n == 2 && s[0] == '.' && s[1] == '.')
        return 0;
      if (n && !(n == 1 && s[0] == '.'))
        real = 1;
      if (!e)
        break;
      s = e + 1;
    }
  return real;
}

int __wrap_main (int argc, char **argv)
{
  (void) argc; (void) argv;
  size_t cap = 65536;
  ssize_t r;
  in = malloc (cap);
  while ((r = read (0, in + len, cap - len)) > 0)
    if ((len += r) == cap)
      in = realloc (in, cap *= 2);
  char *cq = getenv ("CQ_WORK"), *w;
  if (cq)
    w = strdup (cq);
  else
    {
      char b[32];
      snprintf (b, sizeof b, "/tmp/cqh.%ld", (long) getppid ());
      w = strdup (b);
    }
  if (!*w)
    exit (0);
  if (*w != '/')
    {
      char *c = getcwd (NULL, 0);
      if (!c)
        exit (0);
      char *t = cat (c, "/"), *a = cat (t, w);
      free (c); free (t); free (w);
      w = a;
    }
  char *win = cat (w, ".in"), *wout = cat (w, ".out");
  rmtree (w); rmtree (win); rmtree (wout);
  if (mkdir (w, 0700) != 0)
    exit (0);
  if (chdir (w) != 0)
    {
      rmdir (w);
      exit (0);
    }
  unsigned sin = num (1) % 4, sout = num (1) % 6, sfile = num (1), sapp = num (1) & 1;
  unsigned char *sdata;
  size_t slen = take (num (4), &sdata);
  g_args = malloc ((MAX_ARGS + 2) * sizeof *g_args);
  g_args[0] = (char *) "truncate";
  int n = 0;
  size_t nf = 0, ne = 0;
  struct fent *fs = NULL;
  char **es = NULL;
  while (pos < len)
    {
      unsigned kind = num (1) % 5, mode = num (2) & 07777;
      unsigned long long nl = num (2);
      unsigned char *p;
      size_t pl = take (nl, &p);
      unsigned long long dl = num (4);
      unsigned char *d;
      size_t dlen = take (dl, &d);
      char *s = cstr (p, pl);
      if (kind == 0)
        {
          if (n < MAX_ARGS)
            g_args[1 + n++] = s;
          else
            free (s);
        }
      else if (kind == 1)
        {
          es = realloc (es, (ne + 1) * sizeof *es);
          es[ne++] = s;
        }
      else
        {
          int ok = safe (s);
          if (ok)
            {
              for (char *q = s + 1; *q; q++)
                if (*q == '/')
                  {
                    *q = 0;
                    mkdir (s, 0700);
                    *q = '/';
                  }
              if (kind == 2)
                {
                  int fd = open (s, O_WRONLY | O_CREAT | O_TRUNC | O_NONBLOCK, 0600);
                  if (fd >= 0)
                    {
                      wr (fd, d, dlen);
                      close (fd);
                    }
                }
              else if (kind == 3)
                mkdir (s, 0700);
              else
                mkfifo (s, 0600);
            }
          fs = realloc (fs, (nf + 1) * sizeof *fs);
          fs[nf].path = s;
          fs[nf].mode = mode;
          fs[nf++].made = ok;
        }
    }
  g_args[n + 1] = NULL;
  for (size_t i = nf; i-- > 0;)
    if (fs[i].made)
      chmod (fs[i].path, fs[i].mode);
  for (size_t i = 0; environ[i];)
    {
      char *e = environ[i], *eq = strchr (e, '=');
      if (!eq || eq == e || (eq - e == 4 && !strncmp (e, "PATH", 4)))
        {
          i++;
          continue;
        }
      char *nm = strndup (e, eq - e);
      unsetenv (nm);
      free (nm);
    }
  for (size_t i = 0; i < ne; i++)
    {
      char *eq = strchr (es[i], '=');
      if (eq)
        *eq = 0;
      setenv (es[i], eq ? eq + 1 : "", 1);
      free (es[i]);
    }
  free (es);
  int fd = -1, pp[2];
  if (sin == 0)
    fd = open ("/dev/null", O_RDONLY);
  else if (sin == 1 && pipe (pp) == 0)
    {
      wr (pp[1], sdata, slen < PIPE_MAX ? slen : PIPE_MAX);
      close (pp[1]);
      fd = pp[0];
    }
  else if (sin == 2)
    {
      int f = open (win, O_WRONLY | O_CREAT | O_TRUNC, 0600);
      if (f >= 0)
        {
          wr (f, sdata, slen);
          close (f);
        }
      fd = open (win, O_RDONLY);
    }
  if (sin == 3)
    close (0);
  else if (fd >= 0 && fd != 0)
    {
      dup2 (fd, 0);
      close (fd);
    }
  int app = sapp ? O_APPEND : 0;
  fd = -1;
  if (sout == 0)
    fd = open ("/dev/null", O_WRONLY);
  else if (sout == 1)
    fd = open (wout, O_WRONLY | O_CREAT | O_TRUNC | app, 0644);
  else if (sout == 2 && pipe (pp) == 0)
    fd = pp[1];
  else if (sout == 3)
    fd = open ("/dev/full", O_WRONLY);
  else if (sout == 5)
    {
      if (sfile < nf && fs[sfile].made)
        fd = open (fs[sfile].path, O_WRONLY | O_NONBLOCK | app);
      if (fd < 0)
        fd = open ("/dev/null", O_WRONLY);
    }
  if (sout == 4)
    close (1);
  else if (fd >= 0 && fd != 1)
    {
      dup2 (fd, 1);
      close (fd);
    }
  for (size_t i = 0; i < nf; i++)
    free (fs[i].path);
  free (fs); free (win); free (wout); free (w);
  free (in);
  in = NULL;
  return __real_main (n + 1, g_args);
}
