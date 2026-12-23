// main.c
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

/* Link smoke test only. No UART, GPIO or particular board is assumed. */
#include "delay.h"
#include "xil_cache.h"
#include "xparameters.h"

volatile unsigned int completed;

int main(void)
{
    Xil_DCacheDisable();
    short_delay();
    completed = 1;
    return 0;
}
