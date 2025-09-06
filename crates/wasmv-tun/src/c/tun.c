#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <fcntl.h>
#include <unistd.h>
#include <sys/ioctl.h>
#include <linux/if.h>
#include <linux/if_tun.h>

int open_tun(const char *dev)
{
    struct ifreq ifr;
    int fd, err;

    // Open /dev/net/tun with O_RDWR | O_NONBLOCK
    // FIXME: I am not sure if O_NONBLOCK is needed.
    if ((fd = open("/dev/net/tun", O_RDWR | O_NONBLOCK)) < 0)
    {
        // perror("open /dev/net/tun");
        return -1;
    }

    // zeroize ifreq
    memset(&ifr, 0, sizeof(ifr));

    // Create TUN (IFF_TUN | IFF_NO_PI)
    ifr.ifr_flags = IFF_TUN | IFF_NO_PI;
    if (*dev)
    {
        strncpy(ifr.ifr_name, dev, IFNAMSIZ - 1);
        ifr.ifr_name[IFNAMSIZ - 1] = '\0';
    }

    // Request to create TUN with ioctl
    if ((err = ioctl(fd, TUNSETIFF, (void *)&ifr)) < 0)
    {
        // perror("ioctl TUNSETIFF");
        close(fd);
        return -1;
    }

    // printf("TUN device %s created successfully!\n", ifr.ifr_name);
    return fd;
}
