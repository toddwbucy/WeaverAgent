/*
 * A stand-in for bash and for busybox in shell-con's instruments: static, so
 * that it starts with no loader, as the two files a command may start do. It
 * takes bash's arguments, "--noprofile --norc -c -- <command>", and reads the
 * command as one question to a line, "verb" or "verb path", answering each on
 * standard output with what the kernel let it do.
 */
#define _GNU_SOURCE
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/resource.h>
#include <sys/socket.h>
#include <sys/wait.h>
#include <unistd.h>

static const char *why(void) {
    static char other[32];
    if (errno == EACCES)
        return "EACCES";
    if (errno == ENOENT)
        return "ENOENT";
    snprintf(other, sizeof other, "errno %d", errno);
    return other;
}

static void said(int result) { printf("%s\n", result < 0 ? why() : "ok"); }

/* The entries of a folder, on one line. */
static void list(const char *path) {
    struct dirent **names;
    int count = scandir(path, &names, NULL, alphasort);
    if (count < 0) {
        said(-1);
        return;
    }
    for (int i = 0; i < count; i++)
        if (strcmp(names[i]->d_name, ".") && strcmp(names[i]->d_name, ".."))
            printf("%s ", names[i]->d_name);
    printf(".\n");
}

/* Start `path` and say "ran" where its exec did not fail. */
static void start(const char *path) {
    fflush(stdout);
    pid_t child = fork();
    if (child == 0) {
        execl(path, path, (char *)NULL);
        said(-1);
        fflush(stdout);
        _exit(99);
    }
    int status = 0;
    waitpid(child, &status, 0);
    if (!WIFEXITED(status) || WEXITSTATUS(status) != 99)
        printf("ran\n");
}

static void limit(int resource) {
    struct rlimit held;
    getrlimit(resource, &held);
    printf("%llu/%llu ", (unsigned long long)held.rlim_cur,
           (unsigned long long)held.rlim_max);
}

int main(int argc, char **argv) {
    /* Run with no argument, as a program another one starts. */
    if (argc != 6)
        return 0;
    char *command = strdup(argv[5]);
    for (char *line = strtok(command, "\n"); line; line = strtok(NULL, "\n")) {
        char *path = strchr(line, ' ');
        if (path)
            *path++ = '\0';
        if (!strcmp(line, "args")) {
            printf("%d %s %s %s %s\n%s\n", argc, argv[1], argv[2], argv[3], argv[4],
                   argv[5]);
        } else if (!strcmp(line, "env")) {
            for (char **variable = environ; *variable; variable++)
                printf("%s\n", *variable);
        } else if (!strcmp(line, "read")) {
            said(open(path, O_RDONLY));
        } else if (!strcmp(line, "list")) {
            list(path);
        } else if (!strcmp(line, "exec")) {
            start(path);
        } else if (!strcmp(line, "limits")) {
            limit(RLIMIT_AS);
            limit(RLIMIT_NPROC);
            limit(RLIMIT_NOFILE);
            limit(RLIMIT_FSIZE);
            printf("\n");
        } else if (!strcmp(line, "sockets")) {
            int pair[2];
            said(socket(AF_UNIX, SOCK_STREAM, 0));
            said(socketpair(AF_UNIX, SOCK_STREAM, 0, pair));
            said(socket(AF_INET, SOCK_STREAM, 0));
        }
    }
    return 0;
}
