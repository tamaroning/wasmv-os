#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <arpa/inet.h>
#include <sys/socket.h>

#define PORT 2000
#define BUF_SIZE 1024

int main() {
    int sockfd;
    struct sockaddr_in server_addr, client_addr;
    char buffer[BUF_SIZE];
    socklen_t addr_len = sizeof(client_addr);
    ssize_t recv_len;

    // ソケットの作成
    if ((sockfd = socket(AF_INET, SOCK_DGRAM, 0)) < 0) {
        perror("socket");
        exit(EXIT_FAILURE);
    }

    // サーバーアドレス構造体の設定
    memset(&server_addr, 0, sizeof(server_addr));
    server_addr.sin_family = AF_INET;
    server_addr.sin_addr.s_addr = INADDR_ANY; // 任意のIPアドレス
    server_addr.sin_port = htons(PORT);

    // ソケットをアドレスにバインド
    if (bind(sockfd, (const struct sockaddr *)&server_addr, sizeof(server_addr)) < 0) {
        perror("bind");
        close(sockfd);
        exit(EXIT_FAILURE);
    }

    printf("UDPサーバーはポート %d で待機しています...\n", PORT);

    // クライアントからのメッセージを受信
    while (1) {
        recv_len = recvfrom(sockfd, (char *)buffer, BUF_SIZE, 0,
                            (struct sockaddr *)&client_addr, &addr_len);
        if (recv_len < 0) {
            perror("recvfrom");
            close(sockfd);
            exit(EXIT_FAILURE);
        }

        // 受信したメッセージとそのポート番号を表示
        buffer[recv_len] = '\0'; // 文字列の終端を付ける
        printf("ポート %d からのメッセージ: %s\n", PORT, buffer);
    }

    // ソケットのクローズ
    close(sockfd);
    return 0;
}
