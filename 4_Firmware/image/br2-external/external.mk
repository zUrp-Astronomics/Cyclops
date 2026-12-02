# SOURCE: cyclops — 4_Firmware/image/br2-external/external.mk
# AUTHOR: engineer
# DATE: 2026-10-15
# STATUS: active

include $(sort $(wildcard $(BR2_EXTERNAL_CYCLOPS_PATH)/package/*/*.mk))
