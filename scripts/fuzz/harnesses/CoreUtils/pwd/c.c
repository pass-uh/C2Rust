#include <config.h>
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>
#undef open
#undef close
#undef read
#undef write
#undef dup2
#undef pipe
#undef mkdir
#undef rmdir
#undef unlink
#undef chdir
#undef fchdir
#undef chmod
#undef opendir
#undef readdir
#undef closedir
#undef getenv
#undef setenv
#undef clearenv
#undef malloc
#undef calloc
#undef realloc
#undef free
#undef snprintf
#undef strlen
#undef strcmp
#undef strcpy
#undef memcpy
#undef memchr

extern int __real_main (int, char **);

static unsigned char *in;
static size_t inlen, pos;
static char *args[49];
static char wpath[4096];

struct rec { unsigned tag, aux; const unsigned char *name, *data; size_t nlen, dlen; };

static uint32_t rd_int (int n)
{
  uint32_t v = 0;
  for (int i = 0; i < n; i++)
    if (pos < inlen)
      v |= (uint32_t) in[pos++] << (8 * i);
  return v;
}

static size_t rd_len (uint32_t n)
{
  size_t a = inlen - pos, k = n < a ? n : a;
  pos += k;
  return k;
}

static int next_rec (struct rec *r)
{
  if (pos >= inlen)
    return 0;
  r->tag = in[pos++] % 5;
  r->aux = rd_int (2);
  uint32_t n = rd_int (2);
  r->name = in + pos;
  r->nlen = rd_len (n);
  n = rd_int (4);
  r->data = in + pos;
  r->dlen = rd_len (n);
  return 1;
}

static char *cat (const char *a, const void *b, size_t n)
{
  size_t la = strlen (a);
  char *s = malloc (la + n + 1);
  if (!s)
    abort ();
  memcpy (s, a, la);
  if (n)
    memcpy (s + la, b, n);
  s[la + n] = 0;
  return s;
}

static char *clean (const unsigned char *p, size_t n)
{
  const unsigned char *z = n ? memchr (p, 0, n) : NULL;
  if (z)
    n = z - p;
  char *s = malloc (n + 1);
  if (!s)
    abort ();
  size_t o = 0, i = 0;
  while (i < n)
    {
      size_t j = i;
      while (j < n && p[j] != '/')
        j++;
      size_t l = j - i;
      if (l && !(l == 1 && p[i] == '.') && !(l == 2 && p[i] == '.' && p[i + 1] == '.'))
        {
          if (o)
            s[o++] = '/';
          memcpy (s + o, p + i, l);
          o += l;
        }
      i = j + 1;
    }
  s[o] = 0;
  return s;
}

static void wr (int fd, const unsigned char *p, size_t n)
{
  while (n)
    {
      ssize_t w = write (fd, p, n);
      if (w <= 0)
        return;
      p += w;
      n -= w;
    }
}

static void to_fd (int fd, int t)
{
  if (fd < 0)
    close (t);
  else if (fd != t)
    {
      dup2 (fd, t);
      close (fd);
    }
}

static void rm_entry (const char *n);

static void rm_inside (void)
{
  DIR *d = opendir (".");
  char *b = NULL;
  size_t len = 0, cap = 0;
  if (d)
    {
      struct dirent *e;
      while ((e = readdir (d)))
        {
          const char *n = e->d_name;
          size_t l = strlen (n) + 1;
          if (!strcmp (n, ".") || !strcmp (n, ".."))
            continue;
          if (len + l > cap)
            {
              cap = 2 * (len + l);
              char *nb = realloc (b, cap);
              if (!nb)
                abort ();
              b = nb;
            }
          memcpy (b + len, n, l);
          len += l;
        }
      closedir (d);
    }
  for (size_t i = 0; i < len; i += strlen (b + i) + 1)
    rm_entry (b + i);
  free (b);
}

static void rm_entry (const char *n)
{
  if (unlink (n) == 0 || errno != EISDIR)
    return;
  chmod (n, 0700);
  if (chdir (n) != 0)
    return;
  rm_inside ();
  if (chdir ("..") == 0)
    rmdir (n);
}

static int rm_top (const char *p)
{
  if (unlink (p) == 0 || errno == ENOENT)
    return 0;
  if (errno != EISDIR)
    return -1;
  int o = open (".", O_RDONLY | O_CLOEXEC), r = -1;
  if (o < 0)
    return -1;
  chmod (p, 0700);
  if (chdir (p) == 0)
    {
      rm_inside ();
      if (fchdir (o) == 0 && rmdir (p) == 0)
        r = 0;
    }
  close (o);
  return r;
}

int __wrap_main (int argc, char **argv)
{
  (void) argc;
  (void) argv;
  size_t cap = 0;
  for (;;)
    {
      if (inlen == cap)
        {
          size_t nc = cap ? 2 * cap : 65536;
          unsigned char *nb = realloc (in, nc);
          if (!nb)
            abort ();
          in = nb;
          cap = nc;
        }
      ssize_t r = read (0, in + inlen, cap - inlen);
      if (r <= 0)
        break;
      inlen += r;
    }

  char win[4096], wout[4096];
  const char *cw = getenv ("CQ_WORK");
  if (cw)
    {
      if (strlen (cw) + 5 > sizeof wpath)
        exit (0);
      strcpy (wpath, cw);
    }
  else
    snprintf (wpath, sizeof wpath, "/tmp/cqh.%d", (int) getppid ());
  snprintf (win, sizeof win, "%s.in", wpath);
  snprintf (wout, sizeof wout, "%s.out", wpath);
  if (rm_top (wpath) || rm_top (win) || rm_top (wout)
      || mkdir (wpath, 0777) != 0 || chdir (wpath) != 0)
    exit (0);

  unsigned char h[3] = { 0, 0, 0 };
  size_t hdr = inlen < 3 ? inlen : 3;
  for (size_t i = 0; i < hdr; i++)
    h[i] = in[i];
  struct rec r;
  size_t nf = 0, nreg = 0;
  pos = hdr;
  while (next_rec (&r))
    nf += (r.tag == 2 || r.tag == 3);
  struct fent { char *p; unsigned m; int reg; } *fl = calloc (nf + 1, sizeof *fl);
  if (!fl)
    abort ();

  /* Files of the call.  */
  nf = 0;
  pos = hdr;
  while (next_rec (&r))
    {
      if (r.tag != 2 && r.tag != 3)
        continue;
      char *c = clean (r.name, r.nlen);
      if (!*c)
        {
          free (c);
          continue;
        }
      for (char *q = c; *q; q++)
        if (*q == '/')
          {
            *q = 0;
            mkdir (c, 0700);
            *q = '/';
          }
      if (r.tag == 2)
        {
          int fd = open (c, O_WRONLY | O_CREAT | O_TRUNC | O_CLOEXEC, 0600);
          if (fd >= 0)
            {
              wr (fd, r.data, r.dlen);
              close (fd);
            }
          nreg++;
        }
      else
        mkdir (c, 0700);
      fl[nf].p = c;
      fl[nf].m = r.aux & 07777;
      fl[nf].reg = r.tag == 2;
      nf++;
    }

  /* Standard output.  */
  unsigned sk = h[1] % 7;
  if (sk)
    {
      int fd;
      if (sk == 2)
        fd = open ("/dev/null", O_WRONLY);
      else if (sk == 3)
        fd = open ("/dev/full", O_WRONLY);
      else if (sk == 4)
        fd = -1;
      else if (sk >= 5 && nreg)
        {
          size_t k = h[2] % nreg, i;
          for (i = 0;; i++)
            if (fl[i].reg && k-- == 0)
              break;
          fd = open (fl[i].p, O_WRONLY | (sk == 6 ? O_APPEND : 0));
        }
      else
        fd = open (wout, O_WRONLY | O_CREAT | O_TRUNC, 0644);
      to_fd (fd, 1);
    }

  /* Modes, children before parents.  */
  for (size_t i = nf; i-- > 0;)
    chmod (fl[i].p, fl[i].m);
  for (size_t i = 0; i < nf; i++)
    free (fl[i].p);
  free (fl);

  /* Standard input.  */
  int fd = -1;
  unsigned ik = h[0] % 4;
  if (ik == 0)
    {
      int p[2];
      if (pipe (p) == 0)
        {
          size_t left = 65536;
          pos = hdr;
          while (next_rec (&r))
            if (r.tag == 4)
              {
                size_t n = r.dlen < left ? r.dlen : left;
                wr (p[1], r.data, n);
                left -= n;
              }
          close (p[1]);
          fd = p[0];
        }
    }
  else if (ik == 1)
    {
      int o = open (win, O_WRONLY | O_CREAT | O_TRUNC | O_CLOEXEC, 0644);
      if (o >= 0)
        {
          pos = hdr;
          while (next_rec (&r))
            if (r.tag == 4)
              wr (o, r.data, r.dlen);
          close (o);
        }
      fd = open (win, O_RDONLY);
    }
  else if (ik == 2)
    fd = open ("/dev/null", O_RDONLY);
  to_fd (fd, 0);

  /* Environment.  */
  char *path = getenv ("PATH");
  path = path ? cat (path, "", 0) : NULL;
  clearenv ();
  if (path)
    {
      setenv ("PATH", path, 1);
      free (path);
    }
  pos = hdr;
  while (next_rec (&r))
    if (r.tag == 1)
      {
        char *nm = cat ("", r.name, r.nlen), *v;
        if (r.aux & 1)
          {
            char *t = cat (wpath, "/", r.dlen ? 1 : 0);
            v = cat (t, r.data, r.dlen);
            free (t);
          }
        else
          v = cat ("", r.data, r.dlen);
        setenv (nm, v, 1);
        free (nm);
        free (v);
      }

  /* Arguments.  */
  int n = 0;
  args[0] = (char *) "pwd";
  pos = hdr;
  while (n < 47 && next_rec (&r))
    if (r.tag == 0)
      args[++n] = cat ("", r.data, r.dlen);
  args[n + 1] = NULL;
  free (in);
  in = NULL;
  return __real_main (n + 1, args);
}
