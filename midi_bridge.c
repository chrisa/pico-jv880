// ALSA sequencer -> JV-880 Pico UART. Linux, libasound.
#include <alsa/asoundlib.h>
#include <asm/termbits.h>
#include <err.h>
#include <fcntl.h>
#include <poll.h>
#include <signal.h>
#include <sys/file.h>
#include <sys/ioctl.h>
#include <unistd.h>

static volatile sig_atomic_t stopping;

static void stop(int sig) {
    (void)sig;
    stopping = 1;
}

static int check(int rc, const char *action) {
    if (rc < 0)
        errx(1, "%s: %s", action, snd_strerror(rc));
    return rc;
}

static int open_uart(const char *path) {
    int fd = open(path, O_RDWR | O_NOCTTY | O_CLOEXEC);
    if (fd < 0 || flock(fd, LOCK_EX | LOCK_NB) < 0)
        err(1, "%s", path);
    struct termios2 t;
    if (ioctl(fd, TCGETS2, &t) < 0)
        err(1, "read UART settings");
    t.c_iflag = t.c_oflag = t.c_lflag = 0;
    t.c_cflag = BOTHER | CS8 | CLOCAL | CREAD;
    t.c_ispeed = t.c_ospeed = 31250;
    if (ioctl(fd, TCSETS2, &t) < 0 || ioctl(fd, TCGETS2, &t) < 0)
        err(1, "set UART speed");
    if (t.c_ospeed != 31250)
        errx(1, "UART returned %u baud", t.c_ospeed);
    return fd;
}

static void send_bytes(int fd, const unsigned char *data, size_t len) {
    while (len) {
        ssize_t n = write(fd, data, len);
        if (n < 0 && errno == EINTR)
            continue;
        if (n <= 0)
            err(1, "UART write");
        data += n;
        len -= n;
    }
}

int main(int argc, char **argv) {
    if (argc != 2 && argc != 3)
        errx(2, "usage: %s [ALSA_SOURCE] UART", argv[0]);
    const char *source = argc == 3 ? argv[1] : NULL;
    const char *uart = argv[argc - 1];
    signal(SIGINT, stop);
    signal(SIGTERM, stop);
    snd_seq_t *seq;
    check(snd_seq_open(&seq, "default", SND_SEQ_OPEN_INPUT, SND_SEQ_NONBLOCK), "ALSA");
    check(snd_seq_set_client_name(seq, "JV-880 Pico"), "name");
    int port = check(snd_seq_create_simple_port(seq, "MIDI In",
        SND_SEQ_PORT_CAP_WRITE | SND_SEQ_PORT_CAP_SUBS_WRITE,
        SND_SEQ_PORT_TYPE_MIDI_GENERIC | SND_SEQ_PORT_TYPE_APPLICATION), "input port");
    snd_seq_addr_t src = {0};
    if (source)
        check(snd_seq_parse_address(seq, &src, source), "MIDI source");
    snd_midi_event_t *decoder;
    check(snd_midi_event_new(32, &decoder), "decoder");
    snd_midi_event_no_status(decoder, 1);
    int fd = open_uart(uart);
    if (source)
        check(snd_seq_connect_from(seq, port, src.client, src.port), "connect MIDI source");
    fprintf(stderr, "ALSA input %d:%d -> %s, 31250 baud, preserving MIDI channels\n",
        snd_seq_client_id(seq), port, uart);
    int count = check(snd_seq_poll_descriptors_count(seq, POLLIN), "poll count");
    struct pollfd fds[count];
    check(snd_seq_poll_descriptors(seq, fds, count, POLLIN), "poll descriptors");
    unsigned notes = 0;
    while (!stopping) {
        if (poll(fds, count, 250) < 0 && errno != EINTR)
            err(1, "poll");
        snd_seq_event_t *ev;
        int rc = -EAGAIN;
        while (!stopping && (rc = snd_seq_event_input(seq, &ev)) >= 0) {
            if (source && ev->type == SND_SEQ_EVENT_PORT_UNSUBSCRIBED &&
                ev->data.connect.sender.client == src.client &&
                ev->data.connect.sender.port == src.port) {
                stopping = 1;
                break;
            }
            // Only channel voice messages. Skip clock, transport and SysEx.
            switch (ev->type) {
            case SND_SEQ_EVENT_NOTEON:
            case SND_SEQ_EVENT_NOTEOFF:
            case SND_SEQ_EVENT_KEYPRESS:
            case SND_SEQ_EVENT_CONTROLLER:
            case SND_SEQ_EVENT_PGMCHANGE:
            case SND_SEQ_EVENT_CHANPRESS:
            case SND_SEQ_EVENT_PITCHBEND:
                break;
            default:
                continue;
            }
            unsigned char msg[16];
            long len = snd_midi_event_decode(decoder, msg, sizeof(msg), ev);
            if (len <= 0)
                continue;
            send_bytes(fd, msg, len);
            if ((msg[0] & 0xf0) == 0x90 && msg[2] && ++notes == 1)
                fprintf(stderr, "First Note On forwarded\n");
        }
        if (!stopping && rc != -EAGAIN && rc != -EINTR)
            check(rc, "read MIDI");
    }
    // Release sustain and held keys on every channel when the bridge exits.
    for (unsigned channel = 0; channel < 16; ++channel) {
        const unsigned char release[] = {0xb0 | channel, 64, 0,
                                         0xb0 | channel, 123, 0};
        send_bytes(fd, release, sizeof(release));
    }
    close(fd);
    snd_midi_event_free(decoder);
    snd_seq_close(seq);
    return 0;
}
